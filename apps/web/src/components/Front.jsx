import { A } from '@solidjs/router'
import { ChevronLeft, ChevronRight, LogIn, Mail, MapPin, Pause, Play, Phone } from 'lucide-solid'
import { createEffect, createSignal, For, onCleanup, Show } from 'solid-js'
import classroom from '../assets/classroom-1024.webp'
import classroomSmall from '../assets/classroom-640.webp'
import front from '../assets/school-front-1600.webp'
import frontSmall from '../assets/school-front-800.webp'
import office from '../assets/school-office-1600.webp'
import officeSmall from '../assets/school-office-800.webp'
import yard from '../assets/school-yard-1600.webp'
import yardSmall from '../assets/school-yard-800.webp'
import { me, school } from '../lib/session'
import { formatDate } from './ui'
import { site } from '../lib/site'
import Seal from './Seal'

// Stand-ins until the school uploads photos of its own campus. See assets/CREDITS.md.
const STOCK = [
  { small: frontSmall, large: front, widths: [800, 1600] },
  { small: classroomSmall, large: classroom, widths: [640, 1024] },
  { small: yardSmall, large: yard, widths: [800, 1600] },
  { small: officeSmall, large: office, widths: [800, 1600] },
]

/** Cloudinary sends a copy sized for the screen instead of the full photo. */
const sized = (url, width) => url.replace('/image/upload/', `/image/upload/c_limit,w_${width},q_auto,f_auto/`)
/** Photos kept by the app itself come in one size, already made smaller when uploaded. */
const ownPhoto = (url) => (url.includes('/image/upload/') ? { small: sized(url, 800), large: sized(url, 1600), widths: [800, 1600] } : { large: url })
/** The photos of the campus: the school's own, or the stock ones. */
const photos = () => (school()?.cover_urls?.length ? school().cover_urls.map(ownPhoto) : STOCK)

function Photo(props) {
  return (
    <img
      src={props.photo.large}
      srcset={props.photo.widths && `${props.photo.small} ${props.photo.widths[0]}w, ${props.photo.large} ${props.photo.widths[1]}w`}
      sizes={props.photo.widths && (props.small ? '21rem' : '(min-width: 1024px) 70vw, 100vw')}
      alt=""
      loading={props.lazy ? 'lazy' : 'eager'}
      class={`block object-cover ${props.class ?? ''}`}
    />
  )
}

/** One photo, for the page around signing in: the second one, so it differs from the front page. */
export const Cover = (props) => <Photo photo={photos()[1] ?? photos()[0]} class={props.class} />

const EVERY = 6000
const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/** Whether the photos of the front page move. Off from the start for people who ask their device for less motion. */
export const [moving, setMoving] = createSignal(!still())

/** Use as a ref: the element rises into place the first time it is scrolled to, `delay` ms after its neighbors. */
export const reveal = (delay = 0) => (el) => {
  if (still()) return
  el.classList.add('reveal')
  el.style.transitionDelay = `${delay}ms`
  const seen = new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) return
    el.classList.add('reveal-in')
    seen.disconnect()
  }, { rootMargin: '0px 0px -8% 0px' })
  seen.observe(el)
  onCleanup(() => seen.disconnect())
}

/** The photos in turn, each fading into the next while it slowly comes closer. */
export function HeroPhotos(props) {
  const [at, setAt] = createSignal(0)
  // A photo is loaded only when it is about to be shown.
  const [loaded, setLoaded] = createSignal(1)
  const many = () => photos().length > 1
  const go = (n) => {
    const next = n % photos().length
    setLoaded(Math.max(loaded(), next + 1))
    setAt(next)
  }
  createEffect(() => {
    if (!many() || !moving()) return
    const timer = setInterval(() => document.hidden || go(at() + 1), EVERY)
    onCleanup(() => clearInterval(timer))
  })
  return (
    <section class={`relative overflow-hidden rounded-md bg-accent ${props.class ?? ''}`} aria-label="Photos of the school">
      <For each={photos()}>
        {(p, i) => (
          <Show when={i() <= loaded()}>
            <div class="absolute inset-0 transition-opacity duration-1000" classList={{ 'opacity-0': at() !== i() }}>
              <Photo photo={p} class={`size-full ${at() === i() && moving() ? 'photo-closer' : ''}`} />
            </div>
          </Show>
        )}
      </For>
      <Show when={many()}>
        <div class="on-color absolute right-0 bottom-0 flex items-center rounded-tl-md bg-deep px-1 text-surface">
          <For each={photos()}>
            {(_, i) => (
              <button type="button" class="group inline-flex h-11 w-9 items-center justify-center sm:h-8" aria-label={`Photo ${i() + 1} of ${photos().length}`} aria-current={at() === i() ? 'true' : undefined} onClick={() => (setMoving(false), go(i()))}>
                <span class="h-1 w-6 rounded-sm" classList={{ 'bg-second': at() === i(), 'bg-surface/40 group-hover:bg-surface': at() !== i() }} />
              </button>
            )}
          </For>
          <button type="button" class="ml-1 inline-flex h-11 w-9 items-center justify-center border-l border-surface/25 hover:text-second sm:h-8" aria-label={moving() ? 'Stop moving the photos' : 'Move the photos'} onClick={() => setMoving(!moving())}>
            {moving() ? <Pause size={15} /> : <Play size={15} />}
          </button>
        </div>
      </Show>
    </section>
  )
}

/** A band of photos that drifts sideways: the campus, and the photos of the school's pages. */
export function PhotoStrip() {
  const all = () => [...photos(), ...site().featured.filter((p) => p.image).map((p) => ({ large: p.image }))]
  // Repeated until it is wider than any screen, then once more so the end meets the start.
  const row = () => Array.from({ length: Math.ceil(8 / all().length) }, all).flat()
  return (
    <div class="strip overflow-hidden" aria-hidden="true">
      <div class="strip-track flex w-max" style={{ 'animation-play-state': moving() ? 'running' : 'paused' }}>
        <For each={[...row(), ...row()]}>
          {(p) => <div class="pr-4"><Photo photo={p} small class="h-40 w-60 rounded-md sm:h-56 sm:w-84" /></div>}
        </For>
      </div>
    </div>
  )
}

/** A section heading over a bar that draws itself when scrolled to. */
export const Heading = (props) => (
  <div ref={reveal()} class={props.class}>
    <h2 id={props.id} class="text-2xl leading-tight font-semibold text-balance sm:text-3xl">{props.children}</h2>
    <div class="rule mt-3 h-1 w-20 bg-second" />
  </div>
)

/** Home, the school's own pages, and News once there is any. */
const menuLinks = () => [
  { href: '/', title: 'Home', end: true },
  ...site().menu.map((p) => ({ href: `/pages/${p.slug}`, title: p.title, end: true })),
  ...(site().news.length ? [{ href: '/news', title: 'News', end: false }] : []),
]

/** The menu: beside the name on wide screens, in a row below it on phones. */
function SiteMenu(props) {
  return (
    <Show when={menuLinks().length > 1}>
      <nav aria-label="School" class={props.class}>
        <ul class={`flex gap-1 overflow-x-auto text-sm ${props.wide ? 'h-full items-stretch' : 'mx-auto max-w-6xl px-2'}`}>
          <For each={menuLinks()}>
            {(link) => (
              <li class="flex shrink-0">
                <A
                  href={link.href} end={link.end} activeClass="border-second! text-surface!"
                  class={`flex items-center border-b-2 border-transparent px-2 whitespace-nowrap text-surface/85 hover:text-surface ${props.wide ? 'pt-0.5' : 'py-2.5'}`}
                >
                  {link.title}
                </A>
              </li>
            )}
          </For>
        </ul>
      </nav>
    </Show>
  )
}

/** The name at the top of the public pages, the school's pages, and the way to sign in. */
export function FrontBar() {
  return (
    <header class="on-color bg-deep text-surface">
      <div class="mx-auto flex min-h-16 max-w-6xl items-stretch justify-between gap-6 px-4">
        <A href="/" class="flex min-w-0 items-center gap-3 py-2">
          <Seal class="size-11" />
          <span class="min-w-0">
            <span class="block leading-tight font-semibold text-balance">{school().school_name}</span>
            <Show when={school().address}><span class="hidden truncate text-sm text-surface/80 sm:block">{school().address}</span></Show>
          </span>
        </A>
        <div class="flex shrink-0 items-stretch gap-4">
          <SiteMenu wide class="hidden lg:block" />
          <div class="flex items-center">
            <Show when={!me()} fallback={<A href="/" class="btn btn-second">My account</A>}>
              <A href="/login" class="btn btn-second"><LogIn size={16} /> Sign in</A>
            </Show>
          </div>
        </div>
      </div>
      <SiteMenu class="border-t border-surface/15 lg:hidden" />
    </header>
  )
}

/** How to reach the school, at the foot of the public pages. */
export function FrontFooter() {
  return (
    <footer class="on-color bg-deep pb-[env(safe-area-inset-bottom)] text-surface">
      <div class="mx-auto flex max-w-6xl flex-col gap-3 px-4 py-6 text-sm sm:flex-row sm:flex-wrap sm:gap-x-8">
        <p class="w-full font-semibold">{school().school_name}</p>
        <Show when={school().address}><p class="flex gap-2"><MapPin size={17} class="mt-0.5 shrink-0" /> {school().address}</p></Show>
        <Show when={school().contact_phone}>
          <a class="flex gap-2 hover:underline" href={`tel:${school().contact_phone.replace(/[^\d+]/g, '')}`}><Phone size={17} class="mt-0.5 shrink-0" /> {school().contact_phone}</a>
        </Show>
        <Show when={school().contact_email}>
          <a class="flex gap-2 break-all hover:underline" href={`mailto:${school().contact_email}`}><Mail size={17} class="mt-0.5 shrink-0" /> {school().contact_email}</a>
        </Show>
        <A href="/privacy" class="hover:underline">Privacy notice</A>
      </div>
    </footer>
  )
}

/** The campus beside a narrow column: signing in, and everything around it. */
export function FrontFrame(props) {
  return (
    <main class="min-h-dvh bg-surface lg:grid lg:grid-cols-[1fr_27rem]">
      <div class="h-44 overflow-hidden sm:h-60 lg:sticky lg:top-0 lg:h-dvh">
        <Cover class="size-full" />
      </div>
      <div class="flex flex-col px-5 pb-8 lg:min-h-dvh lg:justify-center lg:px-10 lg:py-10">
        <div class="mx-auto w-full max-w-sm">
          <Seal large class="-mt-14 size-28 lg:mt-0 lg:size-32" />
          <p class="mt-3 mb-6 text-xl leading-snug font-semibold text-balance">{school().school_name}</p>
          {props.children}
        </div>
      </div>
    </main>
  )
}

/** A public form page: the school's bar, a title, and the way back. */
export function FormPage(props) {
  return (
    <>
      <FrontBar />
      <main class="mx-auto max-w-2xl px-4 pt-3 pb-12">
        <A href="/" class="inline-flex min-h-11 items-center gap-1 text-sm text-muted"><ChevronLeft size={16} /> Back</A>
        <h1 class="mb-1 text-2xl font-semibold text-balance">{props.title}</h1>
        {props.children}
      </main>
    </>
  )
}

/** One line of the news: the date, the title and the summary, with its first photo. */
export function NewsItem(props) {
  return (
    <li>
      <A href={`/news/${props.post.slug}`} class="group flex gap-4 py-4">
        <div class="min-w-0 flex-1">
          <p class="text-sm text-muted tabular-nums">{props.post.published_on && formatDate(props.post.published_on)}</p>
          <h3 class="font-semibold text-balance group-hover:underline">{props.post.title}</h3>
          <Show when={props.post.summary}><p class="mt-1 line-clamp-2 text-sm text-muted">{props.post.summary}</p></Show>
        </div>
        <Show when={props.post.image}>
          <img src={props.post.image} alt="" loading="lazy" class="h-20 w-28 shrink-0 rounded-md border border-line object-cover sm:h-24 sm:w-36" />
        </Show>
      </A>
    </li>
  )
}
