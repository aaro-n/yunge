import { useEffect, useState } from 'react'
import { useParams, useNavigate } from 'react-router-dom'
import { Button } from '@/shared/ui/button'
import { fetchBook, fetchBookFileUrl } from '@/api/queries/documents'
import type { Book } from '@/api/types'
import { ArrowLeft, Download, FileWarning, RefreshCw } from 'lucide-react'

/**
 * 阅读器（MVP）
 *
 * 浏览器原生 <iframe src> 无法携带 Authorization 头，所以先用鉴权请求
 * 取回 Blob 再转 object URL。后续接入 react-pdf 时，可用
 * `api.blob()` 之外的分段请求直接消费服务端的 Range 能力。
 */
export function ReaderPage() {
  const { id } = useParams<{ id: string }>()
  const navigate = useNavigate()

  const [book, setBook] = useState<Book | null>(null)
  const [fileUrl, setFileUrl] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    if (!id) return
    let objectUrl: string | null = null
    let cancelled = false

    const load = async () => {
      setLoading(true)
      setError(null)
      try {
        const data = await fetchBook(Number(id))
        if (cancelled) return
        setBook(data)

        if (!data.has_file) {
          setError('这本书还没有上传实体文件')
          return
        }

        const url = await fetchBookFileUrl(data.id)
        if (cancelled) {
          URL.revokeObjectURL(url)
          return
        }
        objectUrl = url
        setFileUrl(url)
      } catch (err) {
        if (!cancelled) setError(err instanceof Error ? err.message : '加载失败')
      } finally {
        if (!cancelled) setLoading(false)
      }
    }

    void load()

    return () => {
      cancelled = true
      if (objectUrl) URL.revokeObjectURL(objectUrl)
    }
  }, [id])

  const isEpub = book?.mime_type === 'application/epub+zip'

  return (
    <div className="flex h-full flex-col">
      {/* 阅读器顶栏 */}
      <div className="flex items-center justify-between border-b border-border px-4 py-2">
        <Button variant="ghost" size="sm" onClick={() => { void navigate(`/books/${id}`) }}>
          <ArrowLeft className="mr-1 h-4 w-4" />
          返回详情
        </Button>
        <span className="truncate px-4 text-sm text-muted-foreground">
          {book?.title ?? '加载中...'}
        </span>
        {fileUrl ? (
          <a
            href={fileUrl}
            download={book?.title ?? 'book'}
            className="inline-flex items-center text-sm text-primary hover:underline"
          >
            <Download className="mr-1 h-4 w-4" />
            下载
          </a>
        ) : (
          <div className="w-16" />
        )}
      </div>

      {/* 阅读区域 */}
      <div className="flex flex-1 items-center justify-center overflow-hidden bg-muted/30">
        {loading ? (
          <RefreshCw className="h-6 w-6 animate-spin text-muted-foreground" />
        ) : error ? (
          <div className="max-w-sm text-center text-muted-foreground">
            <FileWarning className="mx-auto h-10 w-10" />
            <p className="mt-3">{error}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-4"
              onClick={() => { void navigate('/library') }}
            >
              返回书架
            </Button>
          </div>
        ) : fileUrl && isEpub ? (
          <div className="max-w-sm p-6 text-center text-muted-foreground">
            <p className="text-lg font-medium">EPUB 阅读器开发中</p>
            <p className="mt-1 text-sm">
              当前可先下载文件用本地阅读器打开；EPUB 渲染将基于 readium/webpub 方案接入。
            </p>
          </div>
        ) : fileUrl ? (
          <iframe
            src={fileUrl}
            title={book?.title ?? 'PDF 阅读器'}
            className="h-full w-full border-0 bg-white"
          />
        ) : null}
      </div>
    </div>
  )
}
