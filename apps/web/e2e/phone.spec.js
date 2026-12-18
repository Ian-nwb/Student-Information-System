import { expect, test } from '@playwright/test'
import { as } from './helpers'

/** Pages that must fit a 360px phone without scrolling sideways. */
const PAGES = {
  registrar: ['/', '/enrollment', '/document-requests', '/grades'],
  cashier: ['/', '/billing/payments', '/billing/statements'],
  parent: ['/', '/my/grades', '/my/bills'],
  hr: ['/', '/hr/employees', '/payroll'],
  owner: ['/site', '/site/new/page', '/front-page', '/news'],
}

for (const [role, paths] of Object.entries(PAGES)) {
  test.describe(role, () => {
    test.use(as(role))
    test(`${role} pages fit a phone @phone`, async ({ page }) => {
      for (const path of paths) {
        await page.goto(path)
        await page.waitForLoadState('networkidle')
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
        expect(overflow, `${path} scrolls sideways`).toBeLessThanOrEqual(1)
      }
    })
  })
}
