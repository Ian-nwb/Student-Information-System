import { A } from '@solidjs/router'
import DevSwitcher from '../components/DevSwitcher'
import School from '../components/School'
import { school } from '../lib/session'

export default function Maintenance() {
  return (
    <main class="mx-auto flex min-h-dvh max-w-sm flex-col justify-center gap-4 p-4">
      <School />
      <div class="panel space-y-2 p-4">
        <h1 class="text-lg font-semibold">System under maintenance</h1>
        <p>{school().maintenance_message || 'Please check back later.'}</p>
      </div>
      <A href="/login" class="text-sm text-muted underline">Administrator sign in</A>
      <DevSwitcher />
    </main>
  )
}
