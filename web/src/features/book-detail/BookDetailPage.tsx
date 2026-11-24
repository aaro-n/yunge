import { useState, useEffect } from 'react'
import { useParams, useNavigate } from 'react-router-dom'
import { Button } from '@/shared/ui/button'
import { Input } from '@/shared/ui/input'
import { Card, CardContent } from '@/shared/ui/card'
import { fetchBook, updateBook, deleteBook, downloadBook } from '@/api/queries/documents'
import type { Book } from '@/api/types'
import {
  ArrowLeft,
  BookOpen,
  FileText,
  Trash2,
  Save,
  ExternalLink,
  Download,
} from 'lucide-react'

export function BookDetailPage() {
  const { id } = useParams<{ id: string }>()
  const navigate = useNavigate()
  const [book, setBook] = useState<Book | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [editing, setEditing] = useState(false)

  // 编辑状态
  const [editTitle, setEditTitle] = useState('')
  const [editAuthor, setEditAuthor] = useState('')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (!id) return
    setLoading(true)
    setError(null)
    fetchBook(Number(id))
      .then((data) => {
        setBook(data)
        setEditTitle(data.title)
        setEditAuthor(data.author)
      })
      .catch((err: unknown) => { setError(err instanceof Error ? err.message : '加载失败') })
      .finally(() => { setLoading(false) })
  }, [id])

  const handleSave = async () => {
    if (!book) return
    setSaving(true)
    try {
      const updated = await updateBook(book.id, {
        title: editTitle,
        author: editAuthor,
      })
      setBook(updated)
      setEditing(false)
    } catch (err) {
      setError(err instanceof Error ? err.message : '保存失败')
    } finally {
      setSaving(false)
    }
  }

  const handleDelete = async () => {
    if (!book || !confirm(`确定要删除「${book.title}」吗？此操作不可撤销。`)) return
    try {
      await deleteBook(book.id)
      void navigate('/library')
    } catch (err) {
      setError(err instanceof Error ? err.message : '删除失败')
    }
  }

  if (loading) {
    return (
      <div className="flex h-64 items-center justify-center text-muted-foreground">
        <div className="h-6 w-6 animate-spin rounded-full border-2 border-primary border-t-transparent" />
      </div>
    )
  }

  if (error || !book) {
    return (
      <div className="text-center">
        <p className="text-red-400">{error ?? '书籍不存在'}</p>
        <Button variant="ghost" className="mt-4" onClick={() => { void navigate('/library') }}>
          <ArrowLeft className="mr-1 h-4 w-4" />
          返回书架
        </Button>
      </div>
    )
  }

  const isEpub = book.mime_type === 'application/epub+zip'

  return (
    <div className="mx-auto max-w-2xl space-y-6">
      {/* 返回按钮 */}
      <Button variant="ghost" size="sm" onClick={() => { void navigate('/library') }}>
        <ArrowLeft className="mr-1 h-4 w-4" />
        返回书架
      </Button>

      {/* 错误提示 */}
      {error && (
        <div className="rounded-lg border border-red-500/50 bg-red-500/10 p-3 text-sm text-red-400">
          {error}
        </div>
      )}

      {/* 封面 & 基本信息 */}
      <Card>
        <CardContent className="flex gap-6 pt-6">
          {/* 封面 */}
          <div className="h-48 w-36 flex-shrink-0 overflow-hidden rounded-lg bg-muted">
            {book.cover_path ? (
              <img
                src={book.cover_path}
                alt={book.title}
                className="h-full w-full object-cover"
              />
            ) : (
              <div className="flex h-full w-full items-center justify-center">
                {isEpub ? (
                  <BookOpen className="h-10 w-10 text-muted-foreground" />
                ) : (
                  <FileText className="h-10 w-10 text-muted-foreground" />
                )}
              </div>
            )}
          </div>

          {/* 信息 */}
          <div className="flex-1 space-y-2">
            {editing ? (
              <>
                <Input
                  value={editTitle}
                  onChange={(e) => setEditTitle(e.target.value)}
                  placeholder="书名"
                />
                <Input
                  value={editAuthor}
                  onChange={(e) => setEditAuthor(e.target.value)}
                  placeholder="作者"
                />
                <div className="flex gap-2">
                  <Button size="sm" onClick={() => { void handleSave() }} disabled={saving}>
                    <Save className="mr-1 h-4 w-4" />
                    {saving ? '保存中...' : '保存'}
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => {
                      setEditing(false)
                      setEditTitle(book.title)
                      setEditAuthor(book.author)
                    }}
                  >
                    取消
                  </Button>
                </div>
              </>
            ) : (
              <>
                <h1 className="text-xl font-bold">{book.title}</h1>
                {book.author && (
                  <p className="text-muted-foreground">{book.author}</p>
                )}
                <div className="flex flex-wrap gap-2 text-xs">
                  <span className="rounded bg-muted px-2 py-0.5 text-muted-foreground">
                    {isEpub ? 'EPUB' : 'PDF'}
                  </span>
                  {book.page_count > 0 && (
                    <span className="rounded bg-muted px-2 py-0.5 text-muted-foreground">
                      {book.page_count} 页
                    </span>
                  )}
                  {book.file_size > 0 && (
                    <span className="rounded bg-muted px-2 py-0.5 text-muted-foreground">
                      {formatFileSize(book.file_size)}
                    </span>
                  )}
                </div>
                <p className="text-xs text-muted-foreground">
                  添加于 {new Date(book.created_at).toLocaleDateString('zh-CN')}
                </p>
              </>
            )}
          </div>
        </CardContent>
      </Card>

      {/* 操作按钮 */}
      <div className="flex gap-2">
        <Button onClick={() => { void navigate(`/read/${book.id}`) }}>
          <ExternalLink className="mr-1 h-4 w-4" />
          开始阅读
        </Button>
        <Button
          variant="outline"
          disabled={!book.has_file}
          onClick={() => {
            downloadBook(book.id, book.title || 'book').catch((err: unknown) => {
              setError(err instanceof Error ? err.message : '下载失败')
            })
          }}
        >
          <Download className="mr-1 h-4 w-4" />
          下载文件
        </Button>
        <Button variant="outline" onClick={() => setEditing(true)}>
          编辑元数据
        </Button>
        <Button variant="outline" onClick={() => { void handleDelete() }} className="text-red-400 hover:bg-red-500/10">
          <Trash2 className="mr-1 h-4 w-4" />
          删除
        </Button>
      </div>
    </div>
  )
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}
