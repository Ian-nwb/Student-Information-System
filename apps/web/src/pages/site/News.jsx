import { createResource, For, Show } from 'solid-js'
import { NewsItem } from '../../components/Front'
import Loading from '../../components/Loading'
import { Message } from '../../components/ui'
import { api } from '../../lib/api'
import { BackLink, PublicFrame } from './PublicPage'

export default function News() {
  const [posts] = createResource(() => api('/public/news'))
  return (
    <PublicFrame>
      <BackLink href="/">Back</BackLink>
      <h1 class="text-2xl font-semibold sm:text-3xl">News and announcements</h1>
      <Show when={!posts.error} fallback={<Message tone="danger">{posts.error.message}</Message>}>
        <Show when={posts()} fallback={<Loading />}>
          <Show when={posts().length} fallback={<p class="mt-4 text-muted">No news yet.</p>}>
            <ul class="mt-2 divide-y divide-line">
              <For each={posts()}>{(post) => <NewsItem post={post} />}</For>
            </ul>
          </Show>
        </Show>
      </Show>
    </PublicFrame>
  )
}
