const BASE_URL = '/api/v1'

interface RequestOptions {
  method?: string
  body?: unknown
}

async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = { 'Content-Type': 'application/json' }
  const token = localStorage.getItem('yunge-auth')
  if (token) {
    try {
      const parsed = JSON.parse(token)
      if (parsed?.state?.token) headers['Authorization'] = `Bearer ${parsed.state.token}`
    } catch { /* ignore */ }
  }

  const res = await fetch(`${BASE_URL}${path}`, {
    method: options.method ?? 'GET',
    headers,
    body: options.body ? JSON.stringify(options.body) : undefined,
  })

  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: res.statusText }))
    throw new Error(err.error ?? '请求失败')
  }

  return res.json()
}

// Phase 2: 替换为 openapi-fetch 生成的类型安全 client
export const api = {
  get: <T>(path: string) => request<T>(path),
  post: <T>(path: string, body: unknown) => request<T>(path, { method: 'POST', body }),
}
