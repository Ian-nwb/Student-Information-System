import { A, useNavigate } from '@solidjs/router'
import { Eye, EyeOff } from 'lucide-solid'
import { createSignal, Show } from 'solid-js'
import { api } from '../lib/api'
import { loadMe, school } from '../lib/session'
import { createAction, Field, Message } from './ui'

/** `onColor` is for the panel in the school's color on the front page. */
export default function SignInForm(props) {
  const navigate = useNavigate()
  const { busy, error, run } = createAction()
  const [shown, setShown] = createSignal(false)
  const submit = (e) => {
    e.preventDefault()
    const body = Object.fromEntries(new FormData(e.currentTarget))
    run(async () => {
      await api('/auth/login', { method: 'POST', body })
      await loadMe()
      navigate('/', { replace: true })
    })
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Email or student number">
        <input class="input text-ink" name="login" autocomplete="username" autocapitalize="none" spellcheck="false" required />
      </Field>
      <Field label="Password">
        <span class="relative block">
          <input class="input pr-12 text-ink" name="password" type={shown() ? 'text' : 'password'} autocomplete="current-password" required />
          <button type="button" class="absolute inset-y-0 right-0 flex w-11 items-center justify-center text-muted" aria-label={shown() ? 'Hide password' : 'Show password'} onClick={() => setShown(!shown())}>
            {shown() ? <EyeOff size={18} /> : <Eye size={18} />}
          </button>
        </span>
      </Field>
      <button class={`btn w-full ${props.onColor ? 'btn-second' : 'btn-primary'}`} disabled={busy()}>{busy() ? 'Signing in' : 'Sign in'}</button>
      <Show when={school().can_email} fallback={<p class="text-sm opacity-85">Forgot your password? Ask the school to reset it.</p>}>
        <A href="/forgot-password" class="inline-flex min-h-11 items-center text-sm underline underline-offset-2">First time here, or forgot your password?</A>
      </Show>
    </form>
  )
}
