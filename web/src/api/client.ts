const BASE_URL = '/api/v1'

interface RequestOptions {
  method?: string
  body?: unknown
  headers?: Record<string, string>
}

/** 带 type/status 的 API 错误，便于上层按类型分支处理 */
export class ApiError extends Error {
  readonly status: number
  readonly type: string

  constructor(message: string, status: number, type: string) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.type = type
  }
}

function getToken(): string | null {
  try {
    const raw = localStorage.getItem('yunge-auth')
    if (!raw) return null
    const parsed = JSON.parse(raw)
    return parsed?.state?.token ?? null
  } catch {
    return null
  }
}

/**
 * Token 失效时通知全站登出。
 * authStore 监听 `yunge:unauthorized` 事件并清理持久化状态，
 * 随后 AuthGuard 会自然重定向到 /login（无需整页刷新）。
 */
function clearAuth(): void {
  localStorage.removeItem('yunge-auth')
  window.dispatchEvent(new CustomEvent('yunge:unauthorized'))
}

function authHeaders(extra?: Record<string, string>): Record<string, string> {
  const headers: Record<string, string> = { ...(extra ?? {}) }
  const token = getToken()
  if (token) headers['Authorization'] = `Bearer ${token}`
  return headers
}

async function toError(res: Response): Promise<ApiError> {
  const body = (await res.json().catch(() => null)) as
    | { error?: string; type?: string }
    | null
  return new ApiError(
    body?.error ?? res.statusText ?? '请求失败',
    res.status,
    body?.type ?? 'unknown',
  )
}

async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const headers = authHeaders({
    'Content-Type': 'application/json',
    ...options.headers,
  })

  const res = await fetch(`${BASE_URL}${path}`, {
    method: options.method ?? 'GET',
    headers,
    body: options.body === undefined ? undefined : JSON.stringify(options.body),
  })

  if (res.status === 401) {
    clearAuth()
    throw await toError(res)
  }

  if (res.status === 204) return undefined as T

  if (!res.ok) throw await toError(res)

  return (await res.json()) as T
}

/** 需要鉴权的二进制读取（阅读器/下载都用它，避免把 Token 塞进 URL） */
async function requestBlob(path: string): Promise<Blob> {
  const res = await fetch(`${BASE_URL}${path}`, { headers: authHeaders() })

  if (res.status === 401) {
    clearAuth()
    throw await toError(res)
  }
  if (!res.ok) throw await toError(res)

  return res.blob()
}

/** multipart 上传：不要手动设置 Content-Type，交给浏览器补 boundary */
async function upload<T>(path: string, form: FormData): Promise<T> {
  const res = await fetch(`${BASE_URL}${path}`, {
    method: 'POST',
    headers: authHeaders(),
    body: form,
  })

  if (res.status === 401) {
    clearAuth()
    throw await toError(res)
  }
  if (!res.ok) throw await toError(res)

  return (await res.json()) as T
}

async function authRequest<T>(path: string, body: unknown): Promise<T> {
  const res = await fetch(`${BASE_URL}${path}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  })

  if (!res.ok) throw await toError(res)

  return (await res.json()) as T
}

export const api = {
  get: <T>(path: string) => request<T>(path),
  post: <T>(path: string, body?: unknown) => request<T>(path, { method: 'POST', body }),
  put: <T>(path: string, body?: unknown) => request<T>(path, { method: 'PUT', body }),
  delete: <T>(path: string) => request<T>(path, { method: 'DELETE' }),
  blob: (path: string) => requestBlob(path),
  upload,
  auth: {
    register: (username: string, password: string) =>
      authRequest<{ token: string; username: string }>('/auth/register', {
        username,
        password,
      }),
    login: (username: string, password: string) =>
      authRequest<{ token: string; username: string }>('/auth/login', {
        username,
        password,
      }),
  },
}
