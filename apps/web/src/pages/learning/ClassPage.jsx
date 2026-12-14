import { A, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, Show } from 'solid-js'
import { PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { hasRole } from '../../lib/session'
import Posts from './Posts'
import Loading from '../../components/Loading'

export default function ClassPage() {
  const params = useParams()
  const [data, { refetch }] = createResource(() => params.id, (id) => api(`/lms/classes/${id}`))
  const c = () => data.latest
  return (
    <>
      <A href={hasRole('faculty') ? '/my/classes' : '/classes'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Classes</A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={c()} fallback={<Loading />}>
          <PageHeader title={c().subject_name} />
          <p class="mb-4 text-sm text-muted">{c().grade_level} {c().section}, {c().teacher ?? 'no teacher yet'}, {c().school_year}</p>
          <Posts posts={c().posts} path={`/lms/classes/${params.id}/posts`} canPost={c().can_post} onChange={refetch} empty="Nothing has been posted in this class yet." />
        </Show>
      </Show>
    </>
  )
}
