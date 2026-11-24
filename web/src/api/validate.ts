// Zod 运行时类型校验 — 与后端 OpenAPI 对齐
// Phase 2: 后续替换为 openapi-fetch 自动生成
import { z } from 'zod'

// ── 基础类型 ──

export const BookSchema = z.object({
  id: z.number(),
  title: z.string(),
  author: z.string(),
  mime_type: z.string(),
  page_count: z.number(),
  cover_path: z.string(),
  file_size: z.number(),
  // 后端已回传；旧缓存响应缺失时给默认值，避免整页校验失败
  metadata_json: z.string().default('{}'),
  has_file: z.boolean().default(false),
  created_at: z.string(),
  updated_at: z.string(),
})
export type Book = z.infer<typeof BookSchema>

export const BookListResponseSchema = z.object({
  books: z.array(BookSchema),
  total: z.number(),
  page: z.number(),
  limit: z.number(),
})
export type BookListResponse = z.infer<typeof BookListResponseSchema>

export const AuthResponseSchema = z.object({
  token: z.string(),
  username: z.string(),
})
export type AuthResponse = z.infer<typeof AuthResponseSchema>

export const ApiErrorSchema = z.object({
  error: z.string(),
  type: z.string().optional(),
  status: z.number().optional(),
})
export type ApiError = z.infer<typeof ApiErrorSchema>

// ── 工具函数：带校验的 fetch 包装 ──

export function validate<T>(schema: z.ZodSchema<T>, data: unknown): T {
  const result = schema.safeParse(data)
  if (!result.success) {
    console.error('[Zod] API 响应校验失败:', result.error.format())
    throw new Error(`数据格式错误: ${result.error.issues.map(i => i.path.join('.') + ': ' + i.message).join('; ')}`)
  }
  return result.data
}
