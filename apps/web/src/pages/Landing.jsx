import { A } from '@solidjs/router'
import { Mail, MapPin, Phone } from 'lucide-solid'
import { createResource, Show } from 'solid-js'
import School from '../components/School'
import { api } from '../lib/api'
import { school } from '../lib/session'

export default function Landing() {
  const [enrollment] = createResource(() => api('/public/enrollment').catch(() => null))
  return (
    <main class="mx-auto flex min-h-dvh max-w-md flex-col justify-center gap-6 p-4">
      <School />
      <div class="panel p-4">
        <h1 class="mb-1 text-lg font-semibold">School information system</h1>
        <p class="mb-4 text-sm text-muted">For enrolled students, parents and school staff.</p>
        <A href="/login" class="btn btn-primary w-full">Sign in</A>
      </div>
      <Show when={enrollment()?.open}>
        <div class="panel p-4">
          <h2 class="mb-1 font-semibold">Enrollment for {enrollment().period.name} is open</h2>
          <p class="mb-4 text-sm text-muted">New students and transferees apply here. Returning students apply from their account.</p>
          <A href="/apply" class="btn w-full">Apply for enrollment</A>
        </div>
      </Show>
      <div class="panel p-4">
        <h2 class="mb-1 font-semibold">Graduates</h2>
        <p class="mb-4 text-sm text-muted">Request Form 137, certificates and other school records. No account needed.</p>
        <A href="/request-document" class="btn w-full">Request a document</A>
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
