import { A } from '@solidjs/router'
import { ArrowRight, CalendarCheck } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import Blocks from '../components/Blocks'
import { FrontBar, FrontFooter, Heading, HeroPhotos, PhotoStrip, reveal } from '../components/Front'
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
    <section ref={reveal()} class="flex gap-4 py-6 sm:gap-5">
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
        <div class="on-color overflow-hidden bg-deep text-surface">
          <div class="mx-auto grid max-w-6xl items-center gap-8 px-4 py-8 lg:grid-cols-[1fr_34rem] lg:gap-12 lg:py-14">
            <div>
              <h1 class="rise text-4xl leading-[1.08] font-semibold text-balance sm:text-5xl lg:text-6xl">{school().school_name}</h1>
              <div class="rule rule-draw mt-5 h-1 w-28 bg-second" />
              <p class="rise mt-5 min-h-14 max-w-md text-lg text-balance text-surface/90" style={{ 'animation-delay': '150ms' }}>
                {levels().length ? levelRange(levels()) : ''}{levels().length && school().address ? ', at ' : ''}{school().address}
              </p>
              <div class="rise mt-6 flex flex-wrap gap-3" style={{ 'animation-delay': '300ms' }}>
                <Show when={period()}>
                  <A href="/apply" class="btn btn-second group px-5 text-base md:min-h-11">
                    Apply for enrollment <ArrowRight size={18} class="transition-transform group-hover:translate-x-1" />
                  </A>
                </Show>
                <A href="/request-document" class="inline-flex min-h-11 items-center rounded-md border border-surface/60 px-5 text-base font-medium hover:bg-surface hover:text-ink">Request a document</A>
              </div>
            </div>
            <div class="rise" style={{ 'animation-delay': '200ms' }}>
              <HeroPhotos class="h-60 sm:h-96 lg:h-[26rem]" />
            </div>
          </div>
          <Show when={site().news.length}>
            <section class="border-t border-surface/20" aria-labelledby="news">
              <div class="mx-auto max-w-6xl px-4 pt-4 pb-6">
                <div class="flex items-center justify-between">
                  <h2 id="news" class="text-lg font-semibold">News</h2>
                  <A href="/news" class="group inline-flex min-h-11 items-center gap-1 text-sm font-medium hover:text-second">
                    All news <ArrowRight size={15} class="transition-transform group-hover:translate-x-1" />
                  </A>
                </div>
                <ul class="grid divide-y divide-surface/20 sm:auto-cols-fr sm:grid-flow-col sm:divide-x sm:divide-y-0">
                  <For each={site().news}>
                    {(post, i) => (
                      <li ref={reveal(i() * 120)} class="py-3 sm:px-5 sm:py-1 sm:first:pl-0">
                        <A href={`/news/${post.slug}`} class="group block">
                          <p class="text-sm text-surface/75 tabular-nums">{post.published_on && formatDate(post.published_on)}</p>
                          <h3 class="mt-0.5 line-clamp-2 font-semibold group-hover:text-second">{post.title}</h3>
                          <Show when={post.summary}><p class="mt-1 line-clamp-2 text-sm text-surface/85">{post.summary}</p></Show>
                        </A>
                      </li>
                    )}
                  </For>
                </ul>
              </div>
            </section>
          </Show>
        </div>

        <Show when={period()}>
          <section class="bg-second text-ink" aria-labelledby="enrollment-open">
            <div ref={reveal()} class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-x-8 gap-y-4 px-4 py-6 sm:py-7">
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
              <A href="/apply" class="group inline-flex min-h-12 shrink-0 items-center gap-2 rounded-md bg-deep px-6 text-base font-semibold text-surface hover:brightness-125">
                Apply for enrollment <ArrowRight size={18} class="transition-transform group-hover:translate-x-1" />
              </A>
            </div>
          </section>
        </Show>

        <Show when={site().home}>
          <section class="bg-surface">
            <div class="mx-auto max-w-6xl px-4 py-10 lg:grid lg:grid-cols-[22rem_1fr] lg:gap-10">
              <Heading class="mb-5">{site().home.title}</Heading>
              <div ref={reveal(120)}><Blocks blocks={site().home.blocks} /></div>
            </div>
          </section>
        </Show>

        <div class="pt-10"><PhotoStrip /></div>

        <Show when={site().featured.length}>
          <section class="mx-auto max-w-6xl px-4 pt-10" aria-labelledby="around">
            <Heading id="around" class="mb-6">Around the school</Heading>
            <ul
              class="grid gap-x-6 gap-y-8 sm:grid-cols-2"
              classList={{ 'lg:grid-cols-3': site().featured.length !== 2 && site().featured.length !== 4, 'lg:grid-cols-4': site().featured.length === 4 }}
            >
              <For each={site().featured}>
                {(page, i) => (
                  <li ref={reveal(i() * 120)}>
                    <A href={`/pages/${page.slug}`} class="group block">
                      <Show when={page.image} fallback={<div class="mb-3 flex aspect-[3/2] items-center justify-center rounded-md border border-line bg-surface"><Seal class="size-20" /></div>}>
                        <div class="mb-3 aspect-[3/2] overflow-hidden rounded-md border border-line">
                          <img src={page.image} alt="" loading="lazy" class="size-full object-cover transition-transform duration-500 group-hover:scale-105 motion-reduce:transition-none" />
                        </div>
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
