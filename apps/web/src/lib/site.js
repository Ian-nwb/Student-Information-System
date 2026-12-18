import { createResource, createRoot } from 'solid-js'
import { api } from './api'

const EMPTY = { menu: [], home: null, news: [], featured: [] }
let resource

/** The public site: menu, the front page's own words, latest news and featured pages. Loaded once a visit. */
export function site() {
  resource ??= createRoot(() => createResource(() => api('/public/site').catch(() => EMPTY)))
  return resource[0]() ?? EMPTY
}

/** After an edit, so the public pages show it. */
export const reloadSite = () => resource?.[1].refetch()

/** Where a page or news post is read. */
export const pageHref = (entry) => (entry.kind === 'news' ? `/news/${entry.slug}` : entry.kind === 'home' ? '/front-page' : `/pages/${entry.slug}`)
