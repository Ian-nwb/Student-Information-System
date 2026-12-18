import { A } from '@solidjs/router'
import { ArrowDown, ArrowUp, ExternalLink, Plus } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, formatDate, Message, PageHeader, when } from '../../components/ui'
import { api } from '../../lib/api'
import { pageHref, reloadSite } from '../../lib/site'

const status = (p) => <Badge tone={p.published ? 'ok' : undefined}>{p.published ? 'Published' : 'Draft'}</Badge>
const shown = (p) => [p.in_menu && 'Menu', p.on_front && 'Front page'].filter(Boolean).join(', ') || 'Its own link only'
const title = (p) => <A href={`/site/${p.id}`} class="font-medium hover:underline">{p.title}</A>

/** The front page, pages such as Facilities, and news: what visitors read without signing in. */
export default function Site() {
  const [entries, { refetch }] = createResource(() => api('/site/pages'))
  const { busy, error, run } = createAction()
  const home = () => entries.latest?.find((e) => e.kind === 'home')
  const pages = () => entries.latest?.filter((e) => e.kind === 'page') ?? []
  const news = () => entries.latest?.filter((e) => e.kind === 'news') ?? []

  /** Swaps a page with the one above or below it. */
  const move = (i, by) => {
    const ids = pages().map((p) => p.id)
    ;[ids[i], ids[i + by]] = [ids[i + by], ids[i]]
    run(() => api('/site/order', { method: 'PUT', body: { ids } })).then(() => (refetch(), reloadSite()))
  }

  return (
    <>
      <PageHeader title="Public website">
        <a href="/front-page" target="_blank" class="btn"><ExternalLink size={16} /> View the front page</a>
      </PageHeader>
      <p class="mb-4 max-w-2xl text-sm text-muted">
        What anyone can read without signing in. Write about the campus, facilities, programs and achievements, and post news for families and visitors.
        Announcements for students and staff only stay under Announcements.
      </p>
      <Message tone="danger">{error()}</Message>
      <Async resource={entries} refetch={refetch} rows={(all) => all} empty="">
        {() => (
          <div class="space-y-8">
            <section>
              <h2 class="mb-2 font-semibold">Front page</h2>
              <div class="panel flex flex-wrap items-center justify-between gap-3 p-4">
                <div>
                  <p class="font-medium">{home().title}</p>
                  <p class="text-sm text-muted">
                    Below the photos and the enrollment notice. {home().published ? `Updated ${when(home().updated_at)}.` : 'Not shown yet.'}
                  </p>
                </div>
                <div class="flex items-center gap-3">
                  {status(home())}
                  <A href={`/site/${home().id}`} class="btn">Edit</A>
                </div>
              </div>
            </section>

            <section>
              <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
                <h2 class="font-semibold">Pages</h2>
                <A href="/site/new/page" class="btn btn-primary"><Plus size={16} /> New page</A>
              </div>
              <Show when={pages().length} fallback={<p class="panel p-4 text-muted">No pages yet. Facilities, About us, Admissions and Programs are good ones to start with.</p>}>
                <DataTable
                  rows={pages()}
                  columns={[
                    { label: 'Title', cell: title },
                    { label: 'Status', cell: status },
                    { label: 'Shown in', cell: shown },
                    { label: 'Updated', cell: (p) => when(p.updated_at) },
                    {
                      // Not a string, so the list keeps the menu's order instead of sorting by it.
                      label: <span>Order</span>,
                      cell: (p) => {
                        const i = pages().indexOf(p)
                        return (
                          <span class="inline-flex gap-1">
                            <button type="button" class="btn px-2" disabled={busy() || i === 0} aria-label={`Move ${p.title} up`} onClick={() => move(i, -1)}><ArrowUp size={16} /></button>
                            <button type="button" class="btn px-2" disabled={busy() || i === pages().length - 1} aria-label={`Move ${p.title} down`} onClick={() => move(i, 1)}><ArrowDown size={16} /></button>
                          </span>
                        )
                      },
                    },
                  ]}
                  mobile={(p) => (
                    <A href={`/site/${p.id}`} class="flex items-center justify-between gap-3">
                      <span><span class="block font-medium">{p.title}</span><span class="text-sm text-muted">{shown(p)}</span></span>
                      {status(p)}
                    </A>
                  )}
                />
              </Show>
              <p class="mt-2 text-sm text-muted">The menu at the top of the public pages lists them in this order.</p>
            </section>

            <section>
              <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
                <h2 class="font-semibold">News</h2>
                <A href="/site/new/news" class="btn btn-primary"><Plus size={16} /> New news post</A>
              </div>
              <Show when={news().length} fallback={<p class="panel p-4 text-muted">No news yet. The front page shows the latest three.</p>}>
                <DataTable
                  rows={news()}
                  columns={[
                    { label: 'Title', cell: title },
                    { label: 'Status', cell: status },
                    { label: 'Date', cell: (p) => (p.published_on ? formatDate(p.published_on) : '') },
                    { label: 'Link', cell: (p) => <Show when={p.published}><a href={pageHref(p)} target="_blank" class="text-accent hover:underline">{pageHref(p)}</a></Show> },
                  ]}
                  mobile={(p) => (
                    <A href={`/site/${p.id}`} class="flex items-center justify-between gap-3">
                      <span><span class="block font-medium">{p.title}</span><span class="text-sm text-muted">{p.published_on ? formatDate(p.published_on) : 'No date yet'}</span></span>
                      {status(p)}
                    </A>
                  )}
                />
              </Show>
            </section>
          </div>
        )}
      </Async>
    </>
  )
}
