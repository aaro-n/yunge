import { cn } from '@/shared/lib/utils'
import type { Book } from '@/api/types'
import { BookOpen, FileText } from 'lucide-react'

interface BookCardProps {
  book: Book
  onClick?: () => void
}

export function BookCard({ book, onClick }: BookCardProps) {
  const isEpub = book.mime_type === 'application/epub+zip'
  const displayAuthor = book.author || '未知作者'
  const displayTitle = book.title || '未命名书籍'

  return (
    <div
      onClick={onClick}
      className={cn(
        'group cursor-pointer rounded-lg border border-border bg-card transition-all hover:border-primary/50 hover:shadow-md',
      )}
    >
      {/* 封面 */}
      <div className="relative aspect-[3/4] overflow-hidden rounded-t-lg bg-muted">
        {book.cover_path ? (
          <img
            src={book.cover_path}
            alt={displayTitle}
            className="h-full w-full object-cover"
          />
        ) : (
          <div className="flex h-full w-full items-center justify-center">
            {isEpub ? (
              <BookOpen className="h-12 w-12 text-muted-foreground" />
            ) : (
              <FileText className="h-12 w-12 text-muted-foreground" />
            )}
          </div>
        )}
      </div>

      {/* 信息 */}
      <div className="p-3">
        <h3 className="truncate text-sm font-medium text-foreground" title={displayTitle}>
          {displayTitle}
        </h3>
        <p className="truncate text-xs text-muted-foreground" title={displayAuthor}>
          {displayAuthor}
        </p>
        <div className="mt-1 flex items-center gap-2">
          <span className="rounded bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground">
            {isEpub ? 'EPUB' : 'PDF'}
          </span>
          {book.page_count > 0 && (
            <span className="text-[10px] text-muted-foreground">{book.page_count} 页</span>
          )}
        </div>
      </div>
    </div>
  )
}
