import { A } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { Show } from 'solid-js'
import classroom from '../assets/classroom-1024.webp'
import classroomSmall from '../assets/classroom-640.webp'
import front from '../assets/school-front-1600.webp'
import frontSmall from '../assets/school-front-800.webp'
import { school } from '../lib/session'
import Seal from './Seal'

// Stand-ins until the school uploads a photo of its own campus. See assets/CREDITS.md.
const STOCK = {
  front: { small: frontSmall, large: front, widths: [800, 1600] },
  classroom: { small: classroomSmall, large: classroom, widths: [640, 1024] },
}

/** Cloudinary sends a copy sized for the screen instead of the full photo. */
const sized = (url, width) => url.replace('/image/upload/', `/image/upload/c_limit,w_${width},q_auto,f_auto/`)

/** A photo of the campus: the school's own, or a stock one. `photo` is "front" or "classroom". */
export function Cover(props) {
  const stock = () => STOCK[props.photo ?? 'front']
  const own = () => school()?.cover_url
  const srcset = () =>
    own()
      ? `${sized(own(), 800)} 800w, ${sized(own(), 1600)} 1600w`
      : `${stock().small} ${stock().widths[0]}w, ${stock().large} ${stock().widths[1]}w`
  return (
    <img
      src={own() ? sized(own(), 1600) : stock().large}
      srcset={srcset()}
      sizes="(min-width: 1024px) 70vw, 100vw"
      alt=""
      class={`block object-cover ${props.class ?? ''}`}
    />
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
        <Cover photo="classroom" class="size-full" />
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
