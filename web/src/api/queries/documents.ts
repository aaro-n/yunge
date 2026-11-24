import { api } from '@/api/client'
import type { Book, BookListResponse } from '@/api/types'
import { BookSchema, BookListResponseSchema, validate } from '@/api/validate'

export async function fetchBooks(page = 1, limit = 20): Promise<BookListResponse> {
  const raw = await api.get<BookListResponse>(`/documents?page=${page}&limit=${limit}`)
  return validate(BookListResponseSchema, raw)
}

export async function fetchBook(id: number): Promise<Book> {
  const raw = await api.get<Book>(`/documents/${id}`)
  return validate(BookSchema, raw)
}

/** 仅创建元数据记录（无实体文件；实体文件请用 uploadBook） */
export async function createBook(data: {
  title: string
  author?: string
  mime_type?: string
}): Promise<Book> {
  const raw = await api.post<Book>('/documents', data)
  return validate(BookSchema, raw)
}

/** 上传实体文件（PDF / EPUB），服务端会校验魔数 */
export async function uploadBook(
  file: File,
  title?: string,
  author?: string,
): Promise<Book> {
  const form = new FormData()
  form.append('file', file)
  if (title?.trim()) form.append('title', title.trim())
  if (author?.trim()) form.append('author', author.trim())

  const raw = await api.upload<Book>('/documents/upload', form)
  return validate(BookSchema, raw)
}

export async function updateBook(
  id: number,
  data: {
    title?: string
    author?: string
    metadata_json?: string
    page_count?: number
  },
): Promise<Book> {
  const raw = await api.put<Book>(`/documents/${id}`, data)
  return validate(BookSchema, raw)
}

export async function deleteBook(id: number): Promise<void> {
  return api.delete(`/documents/${id}`)
}

export async function searchBooks(
  q: string,
  page = 1,
  limit = 20,
): Promise<BookListResponse> {
  const raw = await api.get<BookListResponse>(
    `/documents/search?q=${encodeURIComponent(q)}&page=${page}&limit=${limit}`,
  )
  return validate(BookListResponseSchema, raw)
}

/**
 * 取带鉴权的文件 Blob 并生成 object URL。
 * 浏览器原生 <iframe src> 无法携带 Authorization 头，
 * 因此阅读器必须先取 Blob。调用方负责 revokeObjectURL。
 */
export async function fetchBookFileUrl(id: number): Promise<string> {
  const blob = await api.blob(`/documents/${id}/file`)
  return URL.createObjectURL(blob)
}

/** 触发浏览器下载（同样走鉴权请求） */
export async function downloadBook(id: number, filename: string): Promise<void> {
  const url = await fetchBookFileUrl(id)
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  document.body.appendChild(a)
  a.click()
  a.remove()
  URL.revokeObjectURL(url)
}
