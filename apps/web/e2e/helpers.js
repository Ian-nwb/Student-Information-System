import { expect } from '@playwright/test'
import { fileURLToPath } from 'node:url'

/** The sample school's accounts, by role. */
export const PEOPLE = {
  owner: 'teresita.lacson@example.com',
  admin: 'ramon.bautista@example.com',
  registrar: 'liza.mendoza@example.com',
  cashier: 'jocelyn.ramos@example.com',
  hr: 'arnel.pascual@example.com',
  parent: 'maricel.delacruz@example.com',
  teacher: 'jose.morales@example.com',
}

/** Where the setup keeps a role's signed-in session. */
export const stateFile = (role) => fileURLToPath(new URL(`../test-results/.auth/${role}.json`, import.meta.url))

/** Use in a file or a describe block to start signed in as `role`. */
export const as = (role) => ({ storageState: stateFile(role) })

export function password() {
  const value = process.env.SAMPLE_PASSWORD
  if (!value) throw new Error('Set SAMPLE_PASSWORD to the password the sample school was seeded with')
  return value
}

export async function signIn(page, role) {
  await page.goto('/login')
  await page.getByLabel(/email/i).first().fill(PEOPLE[role])
  await page
    .getByLabel(/password/i)
    .first()
    .fill(password())
  await page.keyboard.press('Enter')
  // Signed in once the sign-in page is left; on a phone, Sign out is inside the menu.
  await page.waitForURL((url) => !url.pathname.startsWith('/login'))
  await expect(page.locator('main')).toBeVisible()
}

/** The text of one column for the first rows of the table on the page. */
export function column(page, index, count = 5) {
  return page.locator('table tbody tr').evaluateAll((rows, [i, n]) => rows.slice(0, n).map((r) => r.cells[i]?.innerText.trim() ?? ''), [index, count])
}
