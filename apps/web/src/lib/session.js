import { createRoot, createSignal } from 'solid-js'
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

export async function loadSchool() {
  const settings = await api('/public/settings')
  setSchool(settings)
  document.title = settings.school_name
  document.documentElement.style.setProperty('--color-accent', settings.accent_color)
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
  setMe(null)
}

watchStatus((status, path) => {
  if (status === 401 && !['/auth/login', '/auth/me'].includes(path) && !path.startsWith('/public/')) setMe(null)
  // Re-read settings so the maintenance page takes over.
  if (status === 503) loadSchool().catch(() => {})
})
