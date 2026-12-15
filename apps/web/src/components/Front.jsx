import { A } from '@solidjs/router'
import { ChevronLeft, ChevronRight, Pause, Play } from 'lucide-solid'
import { createEffect, createSignal, For, onCleanup, Show } from 'solid-js'
import classroom from '../assets/classroom-1024.webp'
import classroomSmall from '../assets/classroom-640.webp'
import front from '../assets/school-front-1600.webp'
import frontSmall from '../assets/school-front-800.webp'
import office from '../assets/school-office-1600.webp'
import officeSmall from '../assets/school-office-800.webp'
import yard from '../assets/school-yard-1600.webp'
import yardSmall from '../assets/school-yard-800.webp'
import { school } from '../lib/session'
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
      sizes={props.photo.widths && '(min-width: 1024px) 70vw, 100vw'}
      alt=""
      loading={props.lazy ? 'lazy' : 'eager'}
      class={`block object-cover ${props.class ?? ''}`}
    />
  )
}

/** One photo, for the page around signing in: the second one, so it differs from the front page. */
export const Cover = (props) => <Photo photo={photos()[1] ?? photos()[0]} class={props.class} />

const EVERY = 6000

/**
 * The photos in turn. They can be swiped, and move on their own until someone
 * takes over. They stay still for people who ask their device for less motion.
 */
export function Carousel(props) {
  let track
  const [at, setAt] = createSignal(0)
  const [playing, setPlaying] = createSignal(!matchMedia('(prefers-reduced-motion: reduce)').matches)
  const [held, setHeld] = createSignal(false)
  const many = () => photos().length > 1
  const go = (n) => track.scrollTo({ left: ((n + photos().length) % photos().length) * track.clientWidth })
  const choose = (n) => (setPlaying(false), go(n))
  createEffect(() => {
    if (!many() || !playing() || held()) return
    const timer = setInterval(() => document.hidden || go(at() + 1), EVERY)
    onCleanup(() => clearInterval(timer))
  })
  // On phones the photos are swiped, so the arrows do not cover them.
  const arrow = 'absolute top-1/2 hidden h-14 w-10 -translate-y-1/2 items-center justify-center bg-surface text-ink hover:bg-second sm:inline-flex'
  return (
    <section
      class={`relative ${props.class ?? ''}`} aria-roledescription="carousel" aria-label="Photos of the school"
      onMouseEnter={() => setHeld(true)} onMouseLeave={() => setHeld(false)}
      onFocusIn={(e) => setHeld(e.target.matches(':focus-visible'))} onFocusOut={() => setHeld(false)}
    >
      <div
        ref={track} class="photo-track flex size-full snap-x snap-mandatory overflow-x-auto"
        onScroll={() => setAt(Math.round(track.scrollLeft / track.clientWidth))} onTouchStart={() => setPlaying(false)}
      >
        <For each={photos()}>{(p, i) => <div class="size-full shrink-0 snap-start"><Photo photo={p} lazy={i() > 0} class="size-full" /></div>}</For>
      </div>
      <Show when={many()}>
        <button type="button" class={`${arrow} left-0 rounded-r-md`} aria-label="Previous photo" onClick={() => choose(at() - 1)}><ChevronLeft size={22} /></button>
        <button type="button" class={`${arrow} right-0 rounded-l-md`} aria-label="Next photo" onClick={() => choose(at() + 1)}><ChevronRight size={22} /></button>
        <div class="on-color absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center rounded-md bg-deep px-1 text-surface">
          <For each={photos()}>
            {(_, i) => (
              <button type="button" class="group inline-flex h-11 w-9 items-center justify-center sm:h-8" aria-label={`Photo ${i() + 1} of ${photos().length}`} aria-current={at() === i() ? 'true' : undefined} onClick={() => choose(i())}>
                <span class="h-1 w-6 rounded-sm" classList={{ 'bg-second': at() === i(), 'bg-surface/40 group-hover:bg-surface': at() !== i() }} />
              </button>
            )}
          </For>
          <button type="button" class="ml-1 inline-flex h-11 w-9 items-center justify-center border-l border-surface/25 hover:text-second sm:h-8" aria-label={playing() ? 'Stop moving the photos' : 'Move the photos'} onClick={() => setPlaying(!playing())}>
            {playing() ? <Pause size={15} /> : <Play size={15} />}
          </button>
        </div>
      </Show>
    </section>
  )
}

/** The name at the top of the public pages. */
export function FrontBar(props) {
  return (
    <header class="bg-deep text-surface">
      <div class="mx-auto flex min-h-16 max-w-6xl items-center justify-between gap-4 px-4 py-2">
        <A href="/" class="flex min-w-0 items-center gap-3">
          <Seal class="size-11" />
          <span class="min-w-0">
            <span class="block leading-tight font-semibold text-balance">{school().school_name}</span>
            <Show when={school().address}><span class="hidden truncate text-sm text-surface/80 sm:block">{school().address}</span></Show>
          </span>
        </A>
        {props.children}
      </div>
    </header>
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
