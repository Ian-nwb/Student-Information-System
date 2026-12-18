import { A } from '@solidjs/router'
import { ArrowRight, CalendarCheck } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import Blocks from '../components/Blocks'
import { Carousel, FrontBar, FrontFooter, NewsItem } from '../components/Front'
import Seal from '../components/Seal'
import { formatDate } from '../components/ui'
import { api } from '../lib/api'
import { levelRange } from '../lib/enrollment'
import { school } from '../lib/session'
import { site } from '../lib/site'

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
      <div class="min-w-0 flex-1 lg:grid lg:grid-cols-[22rem_1fr] lg:gap-10">
        <div>
          <h2 class="text-lg leading-snug font-semibold">{props.title}</h2>
          <p class="text-sm text-muted">{props.who}</p>
        </div>
        <div class="mt-2 max-w-prose lg:mt-0">{props.children}</div>
      </div>
    </section>
  )
}

export default function Landing() {
  const [enrollment] = createResource(() => api('/public/enrollment').catch(() => null))
  const levels = () => enrollment()?.grade_levels ?? []
  const period = () => enrollment()?.open && enrollment().period
  return (
    <>
      <FrontBar />
      <main>
        <h1 class="sr-only">{school().school_name}</h1>
        <div class="bg-deep">
          <div class="mx-auto max-w-6xl lg:px-4">
            <Carousel class="h-56 sm:h-80 lg:h-[32rem]" />
          </div>
        </div>

        <Show when={period()}>
          <section class="border-y-4 border-deep bg-second text-ink" aria-labelledby="enrollment-open">
            <div class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-x-8 gap-y-4 px-4 py-6 sm:py-7">
              <div class="flex min-w-0 items-start gap-4">
                <CalendarCheck size={40} stroke-width={1.75} class="mt-0.5 hidden shrink-0 text-deep sm:block" aria-hidden="true" />
                <div class="min-w-0">
                  <h2 id="enrollment-open" class="text-2xl leading-tight font-semibold text-balance sm:text-3xl">Enrollment for {period().name} is open</h2>
                  <p class="mt-1 text-base">
                    Apply online until <strong class="font-semibold">{formatDate(period().enrollment_closes_on)}</strong>
                    {levels().length ? `. New students and transferees, ${levelRange(levels())}.` : '.'}
                  </p>
                </div>
              </div>
              <A href="/apply" class="inline-flex min-h-12 shrink-0 items-center gap-2 rounded-md bg-deep px-6 text-base font-semibold text-surface hover:brightness-125">
                Apply for enrollment <ArrowRight size={18} />
              </A>
            </div>
          </section>
        </Show>

        <Show when={site().home}>
          <section class="bg-surface">
            <div class="mx-auto max-w-6xl px-4 py-10 lg:grid lg:grid-cols-[22rem_1fr] lg:gap-10">
              <h2 class="mb-4 text-2xl leading-tight font-semibold text-balance">{site().home.title}</h2>
              <Blocks blocks={site().home.blocks} />
            </div>
          </section>
        </Show>

        <Show when={site().news.length}>
          <section class="mx-auto max-w-6xl px-4 pt-10 lg:grid lg:grid-cols-[22rem_1fr] lg:gap-10">
            <div>
              <h2 class="text-2xl font-semibold">News</h2>
              <A href="/news" class="mt-1 inline-flex min-h-11 items-center gap-1 text-sm font-medium text-accent hover:underline">All news <ArrowRight size={15} /></A>
            </div>
            <ul class="max-w-3xl divide-y divide-line border-y border-line">
              <For each={site().news}>{(post) => <NewsItem post={post} />}</For>
            </ul>
          </section>
        </Show>

        <Show when={site().featured.length}>
          <section class="mx-auto max-w-6xl px-4 pt-10" aria-labelledby="around">
            <h2 id="around" class="mb-4 text-2xl font-semibold">Around the school</h2>
            <ul
              class="grid gap-x-6 gap-y-8 sm:grid-cols-2"
              classList={{ 'lg:grid-cols-3': site().featured.length !== 2 && site().featured.length !== 4, 'lg:grid-cols-4': site().featured.length === 4 }}
            >
              <For each={site().featured}>
                {(page) => (
                  <li>
                    <A href={`/pages/${page.slug}`} class="group block">
                      <Show when={page.image} fallback={<div class="mb-3 flex aspect-[3/2] items-center justify-center rounded-md border border-line bg-surface"><Seal class="size-20" /></div>}>
                        <img src={page.image} alt="" loading="lazy" class="mb-3 aspect-[3/2] w-full rounded-md border border-line object-cover" />
                      </Show>
                      <h3 class="font-semibold group-hover:underline">{page.title}</h3>
                      <Show when={page.summary}><p class="mt-1 text-sm text-muted">{page.summary}</p></Show>
                    </A>
                  </li>
                )}
              </For>
            </ul>
          </section>
        </Show>

        <div class="mx-auto max-w-6xl divide-y divide-line px-4 pt-6 pb-12">
          <Service icon={<EnrollIcon />} title="Enroll a new student" who={`New students and transferees${levels().length ? `, ${levelRange(levels())}` : ''}`}>
            <p>Prepare a PSA birth certificate and a 2x2 photo. From Grade 1, also bring the last report card (SF9) and a certificate of good moral character.</p>
            <Show when={period()}>
              <A href="/apply" class="btn btn-primary mt-3">Apply for enrollment</A>
              <p class="mt-1 text-sm text-muted">Open until {formatDate(period().enrollment_closes_on)}.</p>
            </Show>
            <Show when={enrollment.state === 'ready' && !period()}>
              <p class="mt-2 font-medium">Enrollment is closed right now. Contact the school for the next dates.</p>
            </Show>
            <p class="mt-3 text-sm text-muted">
              Already studying here? <A href="/login" class="text-accent underline underline-offset-2">Sign in</A> and re-enroll from your account.
            </p>
          </Service>
          <Service icon={<AccountIcon />} title="See grades and pay school fees" who="Students and parents with an account">
            <p>Report cards, attendance, the statement of account and official receipts are in your account. Pay by GCash, Maya, bank transfer, or cash at the Cashier.</p>
            <p class="mt-2 text-sm text-muted">The school sends the link for your first sign-in once the student is registered.</p>
          </Service>
          <Service icon={<RecordsIcon />} title="Request school records" who="Graduates, no account needed">
            <p>Ask for Form 137, certificates and other records online, then pay and claim them at the school.</p>
            <A href="/request-document" class="btn btn-primary mt-3">Request a document</A>
          </Service>
        </div>
      </main>

      <FrontFooter />
    </>
  )
}
