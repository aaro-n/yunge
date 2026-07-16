// Phase 2: TanStack Query hooks for auth
// 当前阶段使用 fetch 直连，Phase 2 替换为 TanStack Query + openapi-fetch

import { useAuthStore } from '@/features/auth/authStore'

export function useLogin() {
  const login = useAuthStore((s) => s.login)
  return { login }
}

export function useLogout() {
  const logout = useAuthStore((s) => s.logout)
  return { logout }
}
