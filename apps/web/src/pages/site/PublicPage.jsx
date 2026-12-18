import { A, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createEffect, createResource, Show } from 'solid-js'
import Blocks from '../../components/Blocks'
import { FrontBar, FrontFooter } from '../../components/Front'
import Loading from '../../components/Loading'
import { formatDate } from '../../components/ui'
import { api } from '../../lib/api'
import { school } from '../../lib/session'

/** The public bar and footer around a page's own content. */
export function PublicFrame(props) {
  return (
    <div class="flex min-h-dvh flex-col bg-surface">
      <FrontBar />
      <main class="mx-auto w-full max-w-3xl flex-1 px-4 pt-3 pb-14">{props.children}</main>
      <FrontFooter />
    </div>
  )
}

/** The way back, above a public page's title. */
export function BackLink(props) {
  return (
    <A href={props.href} class="inline-flex min-h-11 items-center gap-1 text-sm text-muted hover:text-ink">
      <ChevronLeft size={16} /> {props.children}
    </A>
  )
}

/** A page such as Facilities, or one news post. */
export default function PublicPage() {
  const params = useParams()
  const [page] = createResource(() => params.slug, (slug) => api(`/public/pages/${encodeURIComponent(slug)}`))
  const news = () => page()?.kind === 'news'
  createEffect(() => {
    if (page()) document.title = `${page().title} | ${school().school_name}`
  })
  return (
    <PublicFrame>
      <BackLink href={news() ? '/news' : '/'}>{news() ? 'All news' : 'Back'}</BackLink>
      <Show when={!page.error} fallback={<NotPublished status={page.error?.status} message={page.error?.message} />}>
        <Show when={page()} fallback={<Loading />}>
          <article>
            <h1 class="text-2xl leading-tight font-semibold text-balance sm:text-3xl">{page().title}</h1>
            <Show when={news() && page().published_on}>
              <p class="mt-1 text-sm text-muted">{formatDate(page().published_on)}</p>
            </Show>
            <Show when={page().summary}>
              <p class="mt-3 max-w-prose text-lg text-muted">{page().summary}</p>
            </Show>
            <div class="mt-6">
              <Blocks blocks={page().blocks} />
            </div>
          </article>
        </Show>
      </Show>
    </PublicFrame>
  )
}

function NotPublished(props) {
  return (
    <div>
      <p class="mb-2">{props.status === 404 ? 'This page is not available. It may have been moved or taken down.' : props.message}</p>
      <A href="/" class="underline">Go to the front page</A>
    </div>
  )
}
