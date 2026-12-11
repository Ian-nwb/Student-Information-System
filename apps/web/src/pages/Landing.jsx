import { A } from '@solidjs/router'
import { Mail, MapPin, Phone } from 'lucide-solid'
import { Show } from 'solid-js'
import School from '../components/School'
import { school } from '../lib/session'

export default function Landing() {
  return (
    <main class="mx-auto flex min-h-dvh max-w-md flex-col justify-center gap-6 p-4">
      <School />
      <div class="panel p-4">
        <h1 class="mb-1 text-lg font-semibold">School information system</h1>
        <p class="mb-4 text-sm text-muted">For enrolled students, parents and school staff.</p>
        <A href="/login" class="btn btn-primary w-full">Sign in</A>
      </div>
      <ul class="space-y-2 text-sm text-muted">
        <Show when={school().address}>
          <li class="flex gap-2"><MapPin size={16} class="mt-0.5 shrink-0" /> {school().address}</li>
        </Show>
        <Show when={school().contact_phone}>
          <li class="flex gap-2"><Phone size={16} class="mt-0.5 shrink-0" /> {school().contact_phone}</li>
        </Show>
        <Show when={school().contact_email}>
          <li class="flex gap-2"><Mail size={16} class="mt-0.5 shrink-0" /> {school().contact_email}</li>
        </Show>
      </ul>
    </main>
  )
}
