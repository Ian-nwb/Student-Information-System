import { A } from '@solidjs/router'
import { FrontFrame } from '../components/Front'
import SignInForm from '../components/SignInForm'

export default function Login() {
  return (
    <FrontFrame>
      <h1 class="mb-4 text-sm text-muted">Sign in to your account</h1>
      <SignInForm />
      <div class="mt-4 border-t border-line pt-2 text-sm">
        <A href="/" class="inline-flex min-h-11 items-center underline underline-offset-2">Enrollment and document requests</A>
      </div>
    </FrontFrame>
  )
}
