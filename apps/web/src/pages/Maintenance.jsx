import { A } from '@solidjs/router'
import DevSwitcher from '../components/DevSwitcher'
import { FrontFrame } from '../components/Front'
import { school } from '../lib/session'

export default function Maintenance() {
  return (
    <FrontFrame>
      <h1 class="mb-2 text-lg font-semibold">The system is being worked on</h1>
      <p class="mb-4">{school().maintenance_message || 'Please check back later.'}</p>
      <A href="/login" class="inline-flex min-h-11 items-center text-sm text-muted underline">Administrator sign in</A>
      <DevSwitcher />
    </FrontFrame>
  )
}
