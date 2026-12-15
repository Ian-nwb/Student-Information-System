import { createRoot, createSignal } from 'solid-js'
import { clearYear } from './year'
import { api, watchStatus } from './api'

export const { me, setMe, school, setSchool, bootError, setBootError } = createRoot(() => {
  const [me, setMe] = createSignal(null)
  const [school, setSchool] = createSignal(null)
  const [bootError, setBootError] = createSignal('')
  return { me, setMe, school, setSchool, bootError, setBootError }
})

export const can = (permission) => !!me()?.permissions.includes(permission)
/** Roles with a time record. */
export const STAFF = ['faculty', 'registrar', 'cashier', 'hr', 'maintenance', 'it', 'admin', 'owner']
export const hasRole = (role) => !!me()?.roles.includes(role)

const REMEMBERED = 'school'

/** Puts the school's name, colors and logo on the page. */
function show(settings) {
  setSchool(settings)
  document.title = settings.school_name
  const root = document.documentElement.style
  root.setProperty('--color-accent', settings.accent_color)
  root.setProperty('--color-second', settings.second_color)
  // The bar of a phone's browser follows the school too.
  document.querySelector('meta[name=theme-color]').content = settings.accent_color
  if (settings.logo_url) document.querySelector('link[rel=icon]').href = settings.logo_url
}

export async function loadSchool() {
  const settings = await api('/public/settings')
  show(settings)
  try {
    localStorage.setItem(REMEMBERED, JSON.stringify(settings))
  } catch {
    // Private windows can refuse storage. The page only loses its early colors.
  }
}

// The last known look, so the first screen already has the school's logo and colors.
try {
  const remembered = JSON.parse(localStorage.getItem(REMEMBERED))
  if (remembered?.school_name) show({ ...remembered, maintenance_on: false })
} catch {
  // Nothing remembered yet.
}

/** Resolves to the status that left us signed out: 401 (no session) or 503 (maintenance). */
export async function loadMe() {
  try {
    setMe(await api('/auth/me'))
  } catch (e) {
    if (e.status !== 401 && e.status !== 503) throw e
    setMe(null)
    return e.status
  }
}

export const loginAs = (role) => api('/dev/login-as', { method: 'POST', body: { role } })

export async function boot() {
  setBootError('')
  try {
    await loadSchool()
    const signedOut = await loadMe()
    // Written inline so the bundler removes the bypass from other builds.
    // A 503 means this role is locked out by maintenance, so keep it.
    if (import.meta.env.MODE === 'devbypass' && signedOut === 401) {
      await loginAs('superadmin')
      await loadMe()
    }
  } catch (e) {
    setBootError(e.message)
  }
}

export async function signOut() {
  await api('/auth/logout', { method: 'POST' })
  clearYear()
  setMe(null)
}

watchStatus((status, path) => {
  if (status === 401 && !['/auth/login', '/auth/me'].includes(path) && !path.startsWith('/public/')) setMe(null)
  // Re-read settings so the maintenance page takes over.
  if (status === 503) loadSchool().catch(() => {})
})
