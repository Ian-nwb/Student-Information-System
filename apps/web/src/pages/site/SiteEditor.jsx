import { A, useBeforeLeave, useNavigate, useParams } from '@solidjs/router'
import { ArrowDown, ArrowUp, ChevronLeft, ExternalLink, ImagePlus, Pilcrow, Trash2 } from 'lucide-solid'
import { createEffect, createResource, createSignal, For, Match, onCleanup, Show, Switch } from 'solid-js'
import { createStore, reconcile, unwrap } from 'solid-js/store'
import Blocks from '../../components/Blocks'
import Loading from '../../components/Loading'
import { createAction, Field, Message } from '../../components/ui'
import { api } from '../../lib/api'
import { shrink } from '../../lib/images'
import { pageHref, reloadSite } from '../../lib/site'

const KINDS = {
  home: { name: 'Front page', titleHint: 'The heading above your text on the front page, such as About the school.' },
  page: { name: 'Page', titleHint: 'Also its name in the menu and its web address, such as Facilities.' },
  news: { name: 'News post', titleHint: 'Say what happened or what is coming, such as Grade 6 recognition on March 27.' },
}

const BLANK = { title: '', summary: '', blocks: [{ type: 'text', text: '' }], published: false, in_menu: true, on_front: true, published_on: '' }

function IconButton(props) {
  return (
    <button type="button" class="inline-flex size-11 items-center justify-center rounded-md text-muted hover:bg-canvas hover:text-ink disabled:opacity-40 md:size-9" aria-label={props.label} title={props.label} disabled={props.disabled} onClick={props.onClick}>
      {props.children}
    </button>
  )
}

/** Writes a page, a news post or the front page's own section as text and photos. */
export default function SiteEditor() {
  const params = useParams()
  const navigate = useNavigate()
  const isNew = () => !!params.kind
  const [saved, { refetch }] = createResource(() => !isNew() && params.id, (id) => api(`/site/pages/${id}`))
  const [page, setPage] = createStore(structuredClone(BLANK))
  const [dirty, setDirty] = createSignal(false)
  const [preview, setPreview] = createSignal(false)
  const [notice, setNotice] = createSignal('')
  const { busy, error, run } = createAction()
  const upload = createAction()

  createEffect(() => {
    const p = saved()
    if (p) setPage(reconcile({ ...p, published_on: p.published_on ?? '' }))
  })
  const kind = () => (isNew() ? params.kind : saved()?.kind)
  const info = () => KINDS[kind()] ?? KINDS.page
  const edit = (...path) => (setPage(...path), setDirty(true), setNotice(''))

  // Leaving with unsaved work asks first, inside the app and when closing the tab.
  useBeforeLeave((e) => {
    if (dirty() && !e.defaultPrevented && !confirm('Leave without saving? Your changes will be lost.')) e.preventDefault()
  })
  const warn = (e) => dirty() && e.preventDefault()
  window.addEventListener('beforeunload', warn)
  onCleanup(() => window.removeEventListener('beforeunload', warn))

  /** "Text 2", "Photo 1": counted by kind, for screen readers. */
  const nth = (i) => page.blocks.slice(0, i + 1).filter((b) => b.type === page.blocks[i].type).length
  const move = (i, by) => {
    const blocks = [...page.blocks]
    ;[blocks[i], blocks[i + by]] = [blocks[i + by], blocks[i]]
    edit('blocks', blocks)
  }
  const remove = (i) => edit('blocks', page.blocks.filter((_, n) => n !== i))
  const addText = () => edit('blocks', page.blocks.length, { type: 'text', text: '' })
  const addImage = (e) => {
    const input = e.currentTarget
    const files = [...input.files]
    if (!files.length) return
    upload.run(async () => {
      for (const file of files) {
        const form = new FormData()
        form.append('file', await shrink(file))
        const { url } = await api('/site/images', { method: 'POST', form })
        edit('blocks', page.blocks.length, { type: 'image', url, caption: '' })
      }
    }).then(() => (input.value = ''))
  }

  const save = (e) => {
    e.preventDefault()
    const p = unwrap(page)
    const body = {
      title: p.title,
      summary: p.summary,
      blocks: p.blocks.map((b) => (b.type === 'text' ? { type: 'text', text: b.text } : { type: 'image', url: b.url, caption: b.caption })),
      published: p.published,
      in_menu: p.in_menu,
      on_front: p.on_front,
      published_on: p.published_on || null,
    }
    run(async () => {
      if (isNew()) {
        const { id } = await api('/site/pages', { method: 'POST', body: { kind: params.kind, ...body } })
        setDirty(false)
        reloadSite()
        navigate(`/site/${id}`, { replace: true })
      } else {
        await api(`/site/pages/${params.id}`, { method: 'PUT', body })
        setDirty(false)
        reloadSite()
        await refetch()
        setNotice(p.published ? 'Saved. Visitors see the new version now.' : 'Saved as a draft. Visitors do not see it yet.')
      }
    })
  }

  const destroy = () => {
    if (!confirm(`Delete "${page.title}"? Its photos are deleted too. This cannot be undone.`)) return
    run(async () => {
      await api(`/site/pages/${params.id}`, { method: 'DELETE' })
      setDirty(false)
      reloadSite()
      navigate('/site', { replace: true })
    })
  }

  const tab = (on) => `-mb-px border-b-2 px-3 py-2 text-sm font-medium ${on ? 'border-accent text-ink' : 'border-transparent text-muted hover:text-ink'}`

  return (
    <Show when={!saved.error} fallback={<p class="panel p-4 text-danger" role="alert">{saved.error?.message}</p>}>
      <Show when={isNew() || saved()} fallback={<div class="panel"><Loading /></div>}>
        <A href="/site" class="mb-1 inline-flex min-h-11 items-center gap-1 text-sm text-muted hover:text-ink md:min-h-8"><ChevronLeft size={16} /> Public website</A>
        <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
          <h1 class="text-xl font-semibold">{isNew() ? `New ${info().name.toLowerCase()}` : page.title || info().name}</h1>
          <Show when={!isNew() && saved()?.published}>
            <a href={pageHref({ kind: kind(), slug: saved().slug })} target="_blank" class="btn"><ExternalLink size={16} /> View on the site</a>
          </Show>
        </div>

        <form class="grid items-start gap-6 lg:grid-cols-[1fr_18rem]" onSubmit={save}>
          <div class="min-w-0 space-y-4">
            <div class="panel space-y-4 p-4">
              <Field label="Title" hint={info().titleHint}>
                <input class="input" value={page.title} minlength="2" maxlength="120" required onInput={(e) => edit('title', e.currentTarget.value)} />
              </Field>
              <Show when={kind() !== 'home'}>
                <Field label="Summary" hint="One or two sentences for the lists, the front page and link previews. Up to 300 characters.">
                  <textarea class="input py-2" rows="2" maxlength="300" value={page.summary} onInput={(e) => edit('summary', e.currentTarget.value)} />
                </Field>
              </Show>
            </div>

            <div class="panel">
              <div class="flex gap-1 border-b border-line px-2" role="tablist">
                <button type="button" role="tab" aria-selected={!preview()} class={tab(!preview())} onClick={() => setPreview(false)}>Write</button>
                <button type="button" role="tab" aria-selected={preview()} class={tab(preview())} onClick={() => setPreview(true)}>Preview</button>
              </div>
              <Show
                when={!preview()}
                fallback={
                  <div class="p-4 sm:p-6">
                    <Show when={page.blocks.length} fallback={<p class="text-muted">Nothing written yet.</p>}>
                      <Blocks blocks={page.blocks.filter((b) => b.type !== 'text' || b.text.trim())} />
                    </Show>
                  </div>
                }
              >
                <ol class="divide-y divide-line">
                  <For each={page.blocks}>
                    {(block, i) => (
                      <li class="p-4">
                        <div class="mb-2 flex items-center justify-between gap-2">
                          <span class="text-sm font-medium text-muted">{block.type === 'text' ? 'Text' : 'Photo'}</span>
                          <span class="flex">
                            <IconButton label="Move up" disabled={i() === 0} onClick={() => move(i(), -1)}><ArrowUp size={16} /></IconButton>
                            <IconButton label="Move down" disabled={i() === page.blocks.length - 1} onClick={() => move(i(), 1)}><ArrowDown size={16} /></IconButton>
                            <IconButton label={block.type === 'text' ? 'Remove this text' : 'Remove this photo'} onClick={() => remove(i())}><Trash2 size={16} /></IconButton>
                          </span>
                        </div>
                        <Switch>
                          <Match when={block.type === 'text'}>
                            <textarea
                              class="input py-2 leading-relaxed" rows="7" maxlength="10000" aria-label={`Text ${nth(i())}`}
                              value={block.text} onInput={(e) => edit('blocks', i(), 'text', e.currentTarget.value)}
                            />
                          </Match>
                          <Match when={block.type === 'image'}>
                            <img src={block.url} alt="" class="max-h-72 w-full rounded-md border border-line bg-canvas object-contain" />
                            <input
                              class="input mt-2" maxlength="200" placeholder="Caption, such as The new science laboratory, opened June 2026"
                              aria-label={`Caption of photo ${nth(i())}`} value={block.caption} onInput={(e) => edit('blocks', i(), 'caption', e.currentTarget.value)}
                            />
                          </Match>
                        </Switch>
                      </li>
                    )}
                  </For>
                </ol>
                <div class="space-y-3 border-t border-line p-4">
                  <div class="flex flex-wrap gap-2">
                    <button type="button" class="btn" disabled={page.blocks.length >= 60} onClick={addText}><Pilcrow size={16} /> Add text</button>
                    <label class="btn" classList={{ 'pointer-events-none opacity-50': upload.busy() || page.blocks.length >= 60 }}>
                      <ImagePlus size={16} /> {upload.busy() ? 'Uploading' : 'Add photos'}
                      <input type="file" class="sr-only" multiple accept="image/png,image/jpeg,image/webp" disabled={upload.busy()} onChange={addImage} />
                    </label>
                  </div>
                  <Message tone="danger">{upload.error()}</Message>
                  <p class="text-sm text-muted">
                    Leave a blank line between paragraphs. Start a line with ## and a space for a heading, or with - and a space for a list item.
                    Web addresses become links. Photos are PNG, JPG or WebP, up to 8 MB; large ones are made smaller first.
                  </p>
                </div>
              </Show>
            </div>
          </div>

          <aside class="panel space-y-4 p-4 lg:sticky lg:top-4">
            <label class="flex gap-3">
              <input type="checkbox" class="mt-1 size-4 accent-accent" checked={page.published} onChange={(e) => edit('published', e.currentTarget.checked)} />
              <span>
                <span class="block text-sm font-medium">Published</span>
                <span class="block text-sm text-muted">Visitors can read it. Unpublished, it is a draft only you and other admins see.</span>
              </span>
            </label>
            <Show when={kind() === 'page'}>
              <label class="flex gap-3">
                <input type="checkbox" class="mt-1 size-4 accent-accent" checked={page.in_menu} onChange={(e) => edit('in_menu', e.currentTarget.checked)} />
                <span>
                  <span class="block text-sm font-medium">In the menu</span>
                  <span class="block text-sm text-muted">A link at the top of every public page.</span>
                </span>
              </label>
              <label class="flex gap-3">
                <input type="checkbox" class="mt-1 size-4 accent-accent" checked={page.on_front} onChange={(e) => edit('on_front', e.currentTarget.checked)} />
                <span>
                  <span class="block text-sm font-medium">On the front page</span>
                  <span class="block text-sm text-muted">Under Around the school, with its first photo and the summary.</span>
                </span>
              </label>
            </Show>
            <Show when={kind() === 'news'}>
              <Field label="Date" hint="Left empty, the day it is first published.">
                <input class="input" type="date" value={page.published_on} onInput={(e) => edit('published_on', e.currentTarget.value)} />
              </Field>
            </Show>
            <Message tone="danger">{error()}</Message>
            <Message tone="ok">{notice()}</Message>
            <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-4">
              <button class="btn btn-primary" disabled={busy() || upload.busy()}>{busy() ? 'Saving' : 'Save'}</button>
              <Show when={!isNew() && kind() !== 'home'}>
                <button type="button" class="btn btn-danger" disabled={busy()} onClick={destroy}><Trash2 size={16} /> Delete</button>
              </Show>
            </div>
            <Show when={dirty()}><p class="text-sm text-warn">Not saved yet.</p></Show>
          </aside>
        </form>
      </Show>
    </Show>
  )
}
