import { useAuthStore } from '@/features/auth/authStore'
import { Button } from '@/shared/ui/button'
import { Card, CardContent } from '@/shared/ui/card'
import { useNavigate } from 'react-router-dom'
import { BookOpen, Library, Search } from 'lucide-react'

export function HomePage() {
  const { token, user } = useAuthStore()
  const navigate = useNavigate()

  return (
    <div className="mx-auto max-w-3xl space-y-8">
      <div>
        <h1 className="text-3xl font-bold tracking-tight">
          {token ? `欢迎回来，${user?.username}` : '云阁 Yunge'}
        </h1>
        <p className="mt-2 text-muted-foreground">
          {token ? '继续阅读，或探索你的书库。' : '登录后开始管理你的个人书库。'}
        </p>
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <button
          type="button"
          onClick={() => { void navigate('/library') }}
          className="text-left"
        >
          <Card className="h-full transition-colors hover:border-primary/50">
            <CardContent className="flex items-center gap-4 pt-6">
              <Library className="h-8 w-8 text-primary" />
              <div>
                <h3 className="font-medium">书架</h3>
                <p className="text-sm text-muted-foreground">浏览和管理你的所有书籍</p>
              </div>
            </CardContent>
          </Card>
        </button>

        <button
          type="button"
          onClick={() => { void navigate('/search') }}
          className="text-left"
        >
          <Card className="h-full transition-colors hover:border-primary/50">
            <CardContent className="flex items-center gap-4 pt-6">
              <Search className="h-8 w-8 text-primary" />
              <div>
                <h3 className="font-medium">搜索</h3>
                <p className="text-sm text-muted-foreground">按书名或作者快速查找</p>
              </div>
            </CardContent>
          </Card>
        </button>
      </div>

      {!token && (
        <div className="flex gap-3">
          <Button size="lg" onClick={() => { void navigate('/login') }}>
            <BookOpen className="mr-2 h-5 w-5" />
            登录
          </Button>
          <Button variant="outline" size="lg" onClick={() => { void navigate('/register') }}>
            注册
          </Button>
        </div>
      )}
    </div>
  )
}
