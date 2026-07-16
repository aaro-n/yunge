import { useAuthStore } from '@/features/auth/authStore'
import { Button } from '@/shared/ui/button'
import { Card, CardContent } from '@/shared/ui/card'
import { useLogout } from '@/api/queries/auth'
import { useNavigate } from 'react-router-dom'
import { LogOut, User } from 'lucide-react'

export function SettingsPage() {
  const { user } = useAuthStore()
  const { logout } = useLogout()
  const navigate = useNavigate()

  const handleLogout = () => {
    logout()
    void navigate('/')
  }

  return (
    <div className="mx-auto max-w-2xl space-y-6">
      <div>
        <h1 className="text-2xl font-bold tracking-tight">设置</h1>
        <p className="mt-1 text-sm text-muted-foreground">管理你的账户和应用设置</p>
      </div>

      {/* 账户信息 */}
      <Card>
        <CardContent className="space-y-4 pt-6">
          <h3 className="font-medium">账户信息</h3>
          <div className="flex items-center gap-3 rounded-lg bg-muted/50 p-3">
            <User className="h-5 w-5 text-muted-foreground" />
            <div>
              <p className="text-sm font-medium">{user?.username ?? '未登录'}</p>
              <p className="text-xs text-muted-foreground">当前登录用户</p>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* 退出登录 */}
      <Card>
        <CardContent className="pt-6">
          <Button variant="outline" onClick={() => { handleLogout() }} className="text-red-400 hover:bg-red-500/10">
            <LogOut className="mr-1 h-4 w-4" />
            退出登录
          </Button>
        </CardContent>
      </Card>
    </div>
  )
}
