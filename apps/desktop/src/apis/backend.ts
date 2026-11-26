import type { BackendUser } from '@/types'
import { invoke } from '@tauri-apps/api/core'

export function backendLogin(options: { email: string, password: string }) {
  return invoke<BackendUser>('backend_login', options)
}

export function backendMe() {
  return invoke<BackendUser | null>('backend_me')
}

export function backendLogout() {
  return invoke<void>('backend_logout')
}
