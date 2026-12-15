import { test as setup } from '@playwright/test'
import { PEOPLE, signIn, stateFile } from './helpers'

// Signs in each role once and keeps the session, since the server limits sign-ins.
for (const role of Object.keys(PEOPLE).filter((r) => r !== 'admin')) {
  setup(`sign in as ${role}`, async ({ page }) => {
    await signIn(page, role)
    await page.context().storageState({ path: stateFile(role) })
  })
}
