import { useNavigate } from 'react-router-dom'
import { Button } from '@/shared/ui/button'
import { useAuthStore } from '@/features/auth/authStore'
import { LogIn } from 'lucide-react'

export function Navbar() {
  const { token, user } = useAuthStore()
  const navigate = useNavigate()

  return (
    <header className="flex h-14 items-center justify-between border-b border-border px-6">
      <div />
      <div className="flex items-center gap-3">
        {token ? (
          <span className="text-sm text-muted-foreground">{user?.username ?? '已登录'}</span>
        ) : (
          <Button variant="ghost" size="sm" onClick={() => { void navigate('/login') }}>
            <LogIn className="mr-1 h-4 w-4" />
            登录
          </Button>
        )}
      </div>
    </header>
  )
}
