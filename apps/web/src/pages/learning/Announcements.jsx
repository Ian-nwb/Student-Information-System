import { A } from '@solidjs/router'
import { createEffect, createResource, For, onCleanup, Show } from 'solid-js'
import { PageHeader, when } from '../../components/ui'
import { api } from '../../lib/api'
import { can } from '../../lib/session'
import Posts from './Posts'
import Loading from '../../components/Loading'

export default function Announcements() {
  const [posts, { refetch }] = createResource(() => api('/announcements'))
  const [grades] = createResource(() => can('lms.manage'), () => api('/public/enrollment').then((r) => r.grade_levels))
  // Keeps the email count moving while one is still being sent.
  createEffect(() => {
    if (!posts.latest?.some((p) => !p.email_done)) return
    const timer = setTimeout(refetch, 3000)
    onCleanup(() => clearTimeout(timer))
  })
  return (
    <>
      <PageHeader title="School announcements" />
      <Show when={!posts.error} fallback={<p class="panel p-4 text-danger" role="alert">{posts.error.message}</p>}>
        <Show when={posts.latest} fallback={<Loading />}>
          <Posts posts={posts.latest} path="/announcements" canPost={can('lms.manage')} email grades={grades.latest} onChange={refetch} empty="No school announcements yet." />
        </Show>
      </Show>
    </>
  )
}

/** The three newest, for the home page. Nothing is shown when there are none. */
export function LatestAnnouncements() {
  const [posts] = createResource(() => api('/announcements'))
  return (
    <Show when={!posts.error && posts.latest?.length}>
      <section class="mt-6">
        <div class="mb-2 flex items-center justify-between"><h2 class="text-sm font-medium text-muted">School announcements</h2><A href="/announcements" class="inline-flex min-h-11 items-center text-sm underline md:min-h-0">See all</A></div>
        <ul class="panel divide-y divide-line">
          <For each={posts.latest.slice(0, 3)}>
            {(p) => <li><A href="/announcements" class="block px-4 py-3"><span class="font-medium">{p.title}</span><span class="block truncate text-sm text-muted">{p.body}</span><span class="text-xs text-muted">{when(p.created_at)}</span></A></li>}
          </For>
        </ul>
      </section>
    </Show>
  )
}
