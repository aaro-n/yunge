import { useState, useEffect, useCallback, useRef } from 'react'
import { BookGrid } from './BookGrid'
import { Button } from '@/shared/ui/button'
import { Input } from '@/shared/ui/input'
import { fetchBooks, uploadBook } from '@/api/queries/documents'
import type { Book } from '@/api/types'
import { Plus, RefreshCw, Upload, X, FileUp } from 'lucide-react'

const PAGE_SIZE = 24
const MAX_UPLOAD_MB = 200

export function LibraryPage() {
  const [books, setBooks] = useState<Book[]>([])
  const [total, setTotal] = useState(0)
  const [page, setPage] = useState(1)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [showAddForm, setShowAddForm] = useState(false)

  // 上传表单
  const [file, setFile] = useState<File | null>(null)
  const [newTitle, setNewTitle] = useState('')
  const [newAuthor, setNewAuthor] = useState('')
  const [uploading, setUploading] = useState(false)
  const fileInputRef = useRef<HTMLInputElement>(null)

  const loadBooks = useCallback(async (p: number) => {
    setLoading(true)
    setError(null)
    try {
      const data = await fetchBooks(p, PAGE_SIZE)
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

  const resetForm = () => {
    setFile(null)
    setNewTitle('')
    setNewAuthor('')
    if (fileInputRef.current) fileInputRef.current.value = ''
  }

  const handleUpload = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!file) {
      setError('请选择 PDF 或 EPUB 文件')
      return
    }
    if (file.size > MAX_UPLOAD_MB * 1024 * 1024) {
      setError(`文件不能超过 ${MAX_UPLOAD_MB} MB`)
      return
    }

    setUploading(true)
    setError(null)
    try {
      await uploadBook(file, newTitle, newAuthor)
      resetForm()
      setShowAddForm(false)
      setPage(1)
      void loadBooks(1)
    } catch (err) {
      setError(err instanceof Error ? err.message : '上传失败')
    } finally {
      setUploading(false)
    }
  }

  const totalPages = Math.ceil(total / PAGE_SIZE)

  return (
    <div className="space-y-6">
      {/* 顶栏 */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">书架</h1>
          <p className="mt-1 text-sm text-muted-foreground">共 {total} 本书</p>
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
            上传
          </Button>
        </div>
      </div>

      {/* 错误提示 */}
      {error && (
        <div className="rounded-lg border border-red-500/50 bg-red-500/10 p-3 text-sm text-red-400">
          {error}
        </div>
      )}

      {/* 上传表单 */}
      {showAddForm && (
        <form onSubmit={(e) => { handleUpload(e).catch(console.error) }} className="rounded-lg border border-border bg-card p-4">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="font-medium">上传书籍</h3>
            <button
              type="button"
              onClick={() => { setShowAddForm(false); resetForm() }}
              className="text-muted-foreground hover:text-foreground"
              aria-label="关闭"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <label className="flex cursor-pointer flex-col items-center justify-center gap-2 rounded-lg border border-dashed border-border p-6 text-center hover:border-primary/50">
            <FileUp className="h-6 w-6 text-muted-foreground" />
            <span className="text-sm">
              {file ? file.name : '点击选择 PDF / EPUB 文件'}
            </span>
            <span className="text-xs text-muted-foreground">
              单个文件不超过 {MAX_UPLOAD_MB} MB，服务端会校验真实文件类型
            </span>
            <input
              ref={fileInputRef}
              type="file"
              accept=".pdf,.epub,application/pdf,application/epub+zip"
              className="hidden"
              onChange={(e) => setFile(e.target.files?.[0] ?? null)}
            />
          </label>

          <div className="mt-3 grid gap-3 sm:grid-cols-2">
            <Input
              placeholder="书名（留空则用文件名）"
              value={newTitle}
              onChange={(e) => setNewTitle(e.target.value)}
            />
            <Input
              placeholder="作者"
              value={newAuthor}
              onChange={(e) => setNewAuthor(e.target.value)}
            />
          </div>

          <Button type="submit" className="mt-3" disabled={uploading || !file}>
            <Upload className="mr-1 h-4 w-4" />
            {uploading ? '上传中...' : '开始上传'}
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
