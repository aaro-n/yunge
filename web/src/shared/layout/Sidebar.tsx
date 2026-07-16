import { NavLink } from 'react-router-dom'
import { cn } from '@/shared/lib/utils'
import { BookOpen, Home, Library, Search, Settings, LogOut } from 'lucide-react'
import { useAuthStore } from '@/features/auth/authStore'

const links = [
  { to: '/', label: '首页', icon: Home },
  { to: '/library', label: '书架', icon: Library },
  { to: '/search', label: '搜索', icon: Search },
  { to: '/settings', label: '设置', icon: Settings },
]

export function Sidebar() {
  const { token, logout } = useAuthStore()

  return (
    <aside className="flex w-56 flex-col border-r border-border bg-card">
      <div className="flex h-14 items-center gap-2 border-b border-border px-4">
        <BookOpen className="h-5 w-5 text-primary" />
        <span className="font-semibold">云阁 Yunge</span>
      </div>

      <nav className="flex-1 space-y-1 p-2">
        {links.map(({ to, label, icon: Icon }) => (
          <NavLink
            key={to}
            to={to}
            className={({ isActive }) =>
              cn(
                'flex items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium transition-colors',
                isActive ? 'bg-primary/20 text-primary' : 'text-muted-foreground hover:bg-muted hover:text-foreground',
              )
            }
          >
            <Icon className="h-4 w-4" />
            {label}
          </NavLink>
        ))}
      </nav>

      {token && (
        <div className="border-t border-border p-2">
          <button
            onClick={logout}
            className="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
          >
            <LogOut className="h-4 w-4" />
            退出登录
          </button>
        </div>
      )}
    </aside>
  )
}
