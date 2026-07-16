import { useState, useEffect, useCallback } from 'react'
import { BookGrid } from './BookGrid'
import { Button } from '@/shared/ui/button'
import { Input } from '@/shared/ui/input'
import { fetchBooks, createBook } from '@/api/queries/documents'
import type { Book } from '@/api/types'
import { Plus, RefreshCw, Upload, X } from 'lucide-react'

export function LibraryPage() {
  const [books, setBooks] = useState<Book[]>([])
  const [total, setTotal] = useState(0)
  const [page, setPage] = useState(1)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [showAddForm, setShowAddForm] = useState(false)

  // 新增表单
  const [newTitle, setNewTitle] = useState('')
  const [newAuthor, setNewAuthor] = useState('')
  const [newMimeType, setNewMimeType] = useState('application/pdf')
  const [adding, setAdding] = useState(false)

  const loadBooks = useCallback(async (p: number) => {
    setLoading(true)
    setError(null)
    try {
      const data = await fetchBooks(p, 24)
      setBooks(data.books)
      setTotal(data.total)
    } catch (err) {
      setError(err instanceof Error ? err.message : '加载失败')
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void loadBooks(page)
  }, [page, loadBooks])

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!newTitle.trim()) return
    setAdding(true)
    try {
      await createBook({
        title: newTitle.trim(),
        author: newAuthor.trim() || undefined,
        mime_type: newMimeType,
        file_path: '',
        file_size: 0,
      })
      setNewTitle('')
      setNewAuthor('')
      setShowAddForm(false)
      void loadBooks(page)
    } catch (err) {
      setError(err instanceof Error ? err.message : '添加失败')
    } finally {
      setAdding(false)
    }
  }

  const totalPages = Math.ceil(total / 24)

  return (
    <div className="space-y-6">
      {/* 顶栏 */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">书架</h1>
          <p className="mt-1 text-sm text-muted-foreground">
            共 {total} 本书
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => { void loadBooks(page) }}
            disabled={loading}
          >
            <RefreshCw className={`h-4 w-4 ${loading ? 'animate-spin' : ''}`} />
          </Button>
          <Button size="sm" onClick={() => setShowAddForm(!showAddForm)}>
            <Plus className="mr-1 h-4 w-4" />
            添加
          </Button>
        </div>
      </div>

      {/* 错误提示 */}
      {error && (
        <div className="rounded-lg border border-red-500/50 bg-red-500/10 p-3 text-sm text-red-400">
          {error}
        </div>
      )}

      {/* 添加表单 */}
      {showAddForm && (
        <form onSubmit={(e) => { handleAdd(e).catch(console.error) }} className="rounded-lg border border-border bg-card p-4">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="font-medium">添加书籍</h3>
            <button
              type="button"
              onClick={() => setShowAddForm(false)}
              className="text-muted-foreground hover:text-foreground"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
          <div className="grid gap-3 sm:grid-cols-3">
            <Input
              placeholder="书名 *"
              value={newTitle}
              onChange={(e) => setNewTitle(e.target.value)}
              required
              autoFocus
            />
            <Input
              placeholder="作者"
              value={newAuthor}
              onChange={(e) => setNewAuthor(e.target.value)}
            />
            <select
              value={newMimeType}
              onChange={(e) => setNewMimeType(e.target.value)}
              className="flex h-10 w-full rounded-lg border border-border bg-transparent px-3 py-2 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
            >
              <option value="application/pdf">PDF</option>
              <option value="application/epub+zip">EPUB</option>
            </select>
          </div>
          <Button type="submit" className="mt-3" disabled={adding}>
            <Upload className="mr-1 h-4 w-4" />
            {adding ? '添加中...' : '确认添加'}
          </Button>
        </form>
      )}

      {/* 书籍网格 */}
      {loading && books.length === 0 ? (
        <div className="flex h-64 items-center justify-center text-muted-foreground">
          <RefreshCw className="h-6 w-6 animate-spin" />
        </div>
      ) : (
        <BookGrid books={books} />
      )}

      {/* 分页 */}
      {totalPages > 1 && (
        <div className="flex items-center justify-center gap-2">
          <Button
            variant="outline"
            size="sm"
            disabled={page <= 1}
            onClick={() => setPage((p) => p - 1)}
          >
            上一页
          </Button>
          <span className="text-sm text-muted-foreground">
            {page} / {totalPages}
          </span>
          <Button
            variant="outline"
            size="sm"
            disabled={page >= totalPages}
            onClick={() => setPage((p) => p + 1)}
          >
            下一页
          </Button>
        </div>
      )}
    </div>
  )
}
