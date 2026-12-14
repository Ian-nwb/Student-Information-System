import { A } from '@solidjs/router'
import { createSignal, Show } from 'solid-js'
import { FrontFrame } from '../components/Front'
import { createAction, Field, Message } from '../components/ui'
import { api } from '../lib/api'

/** Asks for a link to set a new password. The answer does not tell whether the account exists. */
export default function ForgotPassword() {
  const [sent, setSent] = createSignal(false)
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const body = Object.fromEntries(new FormData(e.currentTarget))
    run(() => api('/auth/forgot-password', { method: 'POST', body })).then(setSent)
  }
  return (
    <FrontFrame>
      <Show
        when={!sent()}
        fallback={
          <div class="space-y-3 text-sm">
            <p class="font-medium">Check your email.</p>
            <p>If the account exists, a link to set a new password is on its way. It works once and expires in 1 hour.</p>
            <p class="text-muted">Nothing after a few minutes? Look in the spam folder, or ask the school to reset your password.</p>
          </div>
        }
      >
        <form class="space-y-4" onSubmit={submit}>
          <h1 class="text-lg font-semibold">Set your password</h1>
          <p class="text-sm text-muted">For your first sign-in, or when you forgot it. We email you a link.</p>
          <Message tone="danger">{error()}</Message>
          <Field label="Email or student number" hint="For a student without an email, the link goes to the parent or guardian.">
            <input class="input" name="login" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="254" required />
          </Field>
          <button class="btn btn-primary w-full" disabled={busy()}>Email me a link</button>
        </form>
      </Show>
      <A href="/login" class="mt-4 inline-flex min-h-11 items-center text-sm underline underline-offset-2">Back to sign in</A>
    </FrontFrame>
  )
}
