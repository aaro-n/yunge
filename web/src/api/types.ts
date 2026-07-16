// 共享 TypeScript 类型
// 类型定义 + Zod schema 统一在 api/validate.ts 中管理
export type {
  Book,
  BookListResponse,
  AuthResponse,
  ApiError,
} from './validate'
export { BookSchema, BookListResponseSchema, AuthResponseSchema, validate } from './validate'

export type MimeType = 'application/pdf' | 'application/epub+zip'
