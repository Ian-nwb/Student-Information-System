import { A } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { FrontFrame } from '../components/Front'
import SignInForm from '../components/SignInForm'

export default function Login() {
  return (
    <FrontFrame>
      <h1 class="text-2xl font-semibold">Sign in</h1>
      <p class="mb-5 text-sm text-muted">For students, parents and school staff.</p>
      <SignInForm />
      <div class="mt-4 border-t border-line pt-2 text-sm">
        <A href="/" class="inline-flex min-h-11 items-center gap-1 text-muted hover:text-ink"><ChevronLeft size={16} /> Back to the school's website</A>
      </div>
    </FrontFrame>
  )
}
