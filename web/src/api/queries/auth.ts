// Phase 2: TanStack Query hooks for auth
// 当前使用 zustand store + api client

import { api } from '@/api/client'
import { useAuthStore } from '@/features/auth/authStore'

export function useLogin() {
  const login = useAuthStore((s) => s.login)

  const loginUser = async (username: string, password: string) => {
    const data = await api.auth.login(username, password)
    login(data.username, data.token)
    return data
  }

  return { login: loginUser }
}

export function useRegister() {
  const registerUser = async (username: string, password: string) => {
    const data = await api.auth.register(username, password)
    return data
  }

  return { register: registerUser }
}

export function useLogout() {
  const logout = useAuthStore((s) => s.logout)
  return { logout }
}
