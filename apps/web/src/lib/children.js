import { createResource, createRoot, createSignal } from 'solid-js'
import { api } from './api'
import { hasRole, me } from './session'

/**
 * The student records the signed-in student or parent can see, and which child
 * a parent is looking at. The choice is remembered on this device.
 */
export const { children, refetchChildren, selectedChild, selectChild } = createRoot(() => {
  const family = () => (me() && (hasRole('parent') || hasRole('student')) ? me().id : false)
  const [children, { refetch }] = createResource(family, () => api('/my/students'))
  const key = () => `child:${me()?.id}`
  const [picked, setPicked] = createSignal(null)
  const selectedChild = () => {
    const list = children.latest ?? []
    const id = picked() ?? Number(localStorage.getItem(key()))
    return list.find((c) => c.id === id) ?? list[0]
  }
  const selectChild = (id) => {
    localStorage.setItem(key(), id)
    setPicked(id)
  }
  return { children, refetchChildren: refetch, selectedChild, selectChild }
})
