import { expect, test } from '@playwright/test'
import { PEOPLE, password, signIn } from './helpers'

test('a wrong password is refused with a message', async ({ page }) => {
  await page.goto('/login')
  await page.getByLabel(/email/i).first().fill(PEOPLE.registrar)
  await page
    .getByLabel(/password/i)
    .first()
    .fill(`${password()}-wrong`)
  await page.keyboard.press('Enter')
  await expect(page.getByRole('alert').first()).toBeVisible()
  await expect(page).toHaveURL(/login/)
})

test('signing out goes back to the front page', async ({ page }) => {
  await signIn(page, 'registrar')
  await page.getByRole('button', { name: 'Sign out' }).first().click()
  await expect(page.getByRole('button', { name: 'Sign out' })).toHaveCount(0)
})
