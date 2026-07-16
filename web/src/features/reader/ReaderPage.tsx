import { useParams, useNavigate } from 'react-router-dom'
import { Button } from '@/shared/ui/button'
import { ArrowLeft } from 'lucide-react'

// Phase 2: 集成 react-pdf / epubjs 阅读器
export function ReaderPage() {
  const { id } = useParams<{ id: string }>()
  const navigate = useNavigate()

  return (
    <div className="flex h-full flex-col">
      {/* 阅读器顶栏 */}
      <div className="flex items-center justify-between border-b border-border px-4 py-2">
        <Button variant="ghost" size="sm" onClick={() => { void navigate(`/books/${id}`) }}>
          <ArrowLeft className="mr-1 h-4 w-4" />
          返回详情
        </Button>
        <span className="text-sm text-muted-foreground">阅读器 — Phase 2 集成</span>
        <div className="w-16" />
      </div>

      {/* 阅读区域（占位） */}
      <div className="flex flex-1 items-center justify-center bg-muted/30">
        <div className="text-center text-muted-foreground">
          <p className="text-lg font-medium">阅读器即将上线</p>
          <p className="mt-1 text-sm">
            Phase 2 将集成 react-pdf 和 epubjs
          </p>
        </div>
      </div>
    </div>
  )
}
