let onStatus = () => {}

/** Lets the session react to expired sign-ins and maintenance mode. */
export const watchStatus = (fn) => (onStatus = fn)

export async function api(path, { method = 'GET', body, form, headers = {} } = {}) {
  let res
  try {
    res = await fetch(`/api${path}`, {
      method,
      headers: body ? { 'Content-Type': 'application/json', ...headers } : headers,
      body: form ?? (body ? JSON.stringify(body) : undefined),
    })
  } catch {
    throw new Error('The server could not be reached. Check your connection and try again.')
  }
  if (res.status === 204) return null
  const data = await res.json().catch(() => null)
  if (res.ok) return data
  onStatus(res.status, path)
  throw Object.assign(new Error(data?.error || 'The server could not be reached'), { status: res.status })
}
