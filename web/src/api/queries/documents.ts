// 书籍/文档 API hooks + Zod 运行时校验
// Phase 2: 后续替换为 TanStack Query + openapi-fetch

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

export async function createBook(data: {
  title: string
  author?: string
  file_path?: string
  file_size?: number
  mime_type?: string
}): Promise<Book> {
  const raw = await api.post<Book>('/documents', data)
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
