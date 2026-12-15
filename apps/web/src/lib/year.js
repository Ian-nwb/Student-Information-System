import { createSignal } from 'solid-js'

const KEY = 'school-year'
const saved = () => {
  try {
    return JSON.parse(sessionStorage.getItem(KEY))
  } catch {
    return null
  }
}

/**
 * The school year picked on any page, kept for the others until sign-out, or null when none
 * was picked. Pages that list school years open on it; the shell shows it when it is not
 * the current year.
 */
const [picked, setPicked] = createSignal(saved())
export const pickedYear = picked

/** Picks the year with `id` from `years`. */
export function pickYear(years, id) {
  const y = years?.find((x) => x.id === id)
  const value = y ? { id: y.id, name: y.name, current: !!y.is_current } : null
  setPicked(value)
  if (value) sessionStorage.setItem(KEY, JSON.stringify(value))
  else sessionStorage.removeItem(KEY)
}

export const clearYear = () => pickYear([], null)

/** An earlier or later year is in effect. */
export const otherYear = () => (picked() && !picked().current ? picked() : null)

/** The picked year if `years` has it, otherwise `otherwise(years)` or the current one. */
export function yearIn(years, otherwise) {
  if (!years) return undefined
  return years.find((y) => y.id === picked()?.id) ?? (otherwise ? otherwise(years) : years.find((y) => y.is_current) ?? years[0])
}
