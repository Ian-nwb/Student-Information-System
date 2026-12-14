import { A } from '@solidjs/router'
import { Mail, MapPin, Phone } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import { Cover, FrontBar } from '../components/Front'
import SignInForm from '../components/SignInForm'
import { formatDate } from '../components/ui'
import { api } from '../lib/api'
import { feeText } from '../lib/documents'
import { school } from '../lib/session'

/* Drawn for these three services, in the school's two colors. */
const EnrollIcon = () => (
  <svg viewBox="0 0 56 56" class="size-14 shrink-0" aria-hidden="true">
    <path d="M6 12 H24 L29 18 H50 V48 H6 Z" fill="var(--color-accent)" />
    <rect x="14" y="5" width="28" height="36" fill="var(--color-surface)" stroke="var(--color-accent)" stroke-width="2.5" />
    <rect x="18.5" y="10" width="9" height="11" fill="var(--color-second)" />
    <path d="M31 12 H38 M31 17 H38 M19 26 H38 M19 31 H33" stroke="var(--color-accent)" stroke-width="2.5" />
    <path d="M6 48 L13 27 H55 L50 48 Z" fill="var(--color-second)" />
  </svg>
)
const AccountIcon = () => (
  <svg viewBox="0 0 56 56" class="size-14 shrink-0" aria-hidden="true">
    <rect x="6" y="6" width="34" height="44" fill="var(--color-accent)" />
    <path d="M12 15 H34 M12 24 H22 M12 32 H22 M12 40 H22" stroke="var(--color-surface)" stroke-width="3" />
    <path d="M26 24 H34 M26 32 H34 M26 40 H30" stroke="var(--color-second)" stroke-width="3" />
    <circle cx="41" cy="40" r="13" fill="var(--color-second)" stroke="var(--color-surface)" stroke-width="3" />
    <path d="M37 47 V33 H42 a4.2 4.2 0 0 1 0 8.4 H37 M34.5 35.8 H47.5 M34.5 39 H47.5" fill="none" stroke="var(--color-accent)" stroke-width="2.2" />
  </svg>
)
const RecordsIcon = () => (
  <svg viewBox="0 0 56 56" class="size-14 shrink-0" aria-hidden="true">
    <path d="M9 4 H36 L47 15 V46 H9 Z" fill="var(--color-accent)" />
    <path d="M36 4 V15 H47 Z" fill="var(--color-second)" />
    <path d="M16 14 H29 M16 22 H40 M16 30 H27" stroke="var(--color-surface)" stroke-width="3" />
    <path d="M32 40 L29 54 L36 50 L43 54 L40 40 Z" fill="var(--color-accent)" stroke="var(--color-surface)" stroke-width="2" />
    <circle cx="36" cy="37" r="9" fill="var(--color-second)" stroke="var(--color-surface)" stroke-width="2.5" />
  </svg>
)

function Service(props) {
  return (
    <section class="flex gap-4 py-6 sm:gap-5">
      {props.icon}
      <div class="min-w-0 flex-1">
        <h2 class="text-lg leading-snug font-semibold">{props.title}</h2>
        <p class="text-sm text-muted">{props.who}</p>
        <div class="mt-2 max-w-prose">{props.children}</div>
      </div>
    </section>
  )
}

export default function Landing() {
  const [enrollment] = createResource(() => api('/public/enrollment').catch(() => null))
  const [documents] = createResource(() => api('/public/documents').catch(() => []))
  const period = () => enrollment()?.open && enrollment().period
  return (
    <>
      <FrontBar />
      <main>
        <div class="bg-deep">
          <div class="mx-auto max-w-6xl lg:grid lg:grid-cols-[1fr_23rem] lg:px-4">
            <div class="h-52 overflow-hidden sm:h-72 lg:h-[31rem]">
              <Cover class="size-full" />
            </div>
            <div class="bg-accent px-5 py-6 text-surface lg:flex lg:flex-col lg:justify-center lg:px-8">
              <h1 class="text-2xl font-semibold">Sign in</h1>
              <p class="mb-5 text-sm text-surface/90">For students, parents and school staff.</p>
              <SignInForm onColor />
            </div>
          </div>
        </div>

        <Show when={period()}>
          <div class="bg-second text-ink">
            <div class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-x-6 gap-y-3 px-4 py-4">
              <p class="text-lg leading-snug font-semibold text-balance">
                Enrollment for {period().name} is open until {formatDate(period().enrollment_closes_on)}.
              </p>
              <A href="/apply" class="btn border-ink bg-ink text-surface hover:bg-ink hover:brightness-125">Apply for enrollment</A>
            </div>
          </div>
        </Show>

        <div class="mx-auto grid max-w-6xl gap-x-12 px-4 pt-4 pb-12 lg:grid-cols-[1fr_23rem]">
          <div class="divide-y divide-line">
            <Service icon={<EnrollIcon />} title="Enroll a new student" who="New students and transferees, Kinder to Grade 12">
              <p>Prepare a PSA birth certificate and a 2x2 photo. From Grade 1, also bring the last report card (SF9) and a certificate of good moral character.</p>
              <Show when={enrollment.state === 'ready' && !period()}>
                <p class="mt-2 font-medium">Enrollment is closed right now. Contact the school for the next dates.</p>
              </Show>
              <p class="mt-2 text-sm text-muted">Already studying here? Sign in and re-enroll from your account.</p>
            </Service>
            <Service icon={<AccountIcon />} title="See grades and pay school fees" who="Students and parents with an account">
              <p>Report cards, attendance, the statement of account and official receipts are in your account. Pay by GCash, Maya, bank transfer, or cash at the Cashier.</p>
              <p class="mt-2 text-sm text-muted">The school sends the link for your first sign-in once the student is registered.</p>
            </Service>
            <Service icon={<RecordsIcon />} title="Request school records" who="Graduates, no account needed">
              <p>Ask for Form 137, certificates and other records online, then pay and claim them at the school.</p>
              <A href="/request-document" class="btn mt-3">Request a document</A>
            </Service>
          </div>

          <Show when={documents()?.length}>
            <aside class="pt-6">
              <h2 class="mb-2 font-semibold">Document fees</h2>
              <table class="w-full text-sm">
                <thead class="sr-only"><tr><th>Document</th><th>Fee</th></tr></thead>
                <tbody class="divide-y divide-line border-y border-line">
                  <For each={documents()}>
                    {(d) => (
                      <tr>
                        <td class="py-2.5 pr-3">
                          {d.name}
                          <span class="block text-muted">{d.processing_days} school {d.processing_days === 1 ? 'day' : 'days'}</span>
                        </td>
                        <td class="py-2.5 text-right align-top font-medium">{feeText(d.fee_centavos)}</td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </aside>
          </Show>
        </div>
      </main>

      <footer class="bg-deep pb-[env(safe-area-inset-bottom)] text-surface">
        <div class="mx-auto flex max-w-6xl flex-col gap-3 px-4 py-6 text-sm sm:flex-row sm:flex-wrap sm:gap-x-8">
          <p class="w-full font-semibold">{school().school_name}</p>
          <Show when={school().address}><p class="flex gap-2"><MapPin size={17} class="mt-0.5 shrink-0" /> {school().address}</p></Show>
          <Show when={school().contact_phone}>
            <a class="flex gap-2 hover:underline" href={`tel:${school().contact_phone.replace(/[^\d+]/g, '')}`}><Phone size={17} class="mt-0.5 shrink-0" /> {school().contact_phone}</a>
          </Show>
          <Show when={school().contact_email}>
            <a class="flex gap-2 break-all hover:underline" href={`mailto:${school().contact_email}`}><Mail size={17} class="mt-0.5 shrink-0" /> {school().contact_email}</a>
          </Show>
        </div>
      </footer>
    </>
  )
}
