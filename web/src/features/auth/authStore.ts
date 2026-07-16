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
