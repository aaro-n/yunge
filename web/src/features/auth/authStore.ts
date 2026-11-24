import { create } from 'zustand'
import { persist } from 'zustand/middleware'

interface User {
  username: string
  token: string
}

interface AuthState {
  token: string | null
  user: User | null
  login: (username: string, token: string) => void
  logout: () => void
}

export const useAuthStore = create<AuthState>()(
  persist(
    (set) => ({
      token: null,
      user: null,
      login: (username, token) => set({ token, user: { username, token } }),
      logout: () => set({ token: null, user: null }),
    }),
    { name: 'yunge-auth' },
  ),
)

// API 层遇到 401 时广播该事件，这里统一清理登录态；
// AuthGuard 会随之把用户送回 /login。
if (typeof window !== 'undefined') {
  window.addEventListener('yunge:unauthorized', () => {
    useAuthStore.getState().logout()
  })
}
