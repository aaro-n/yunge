import { useState, useCallback } from 'react'
import { useNavigate } from 'react-router-dom'
import { Input } from '@/shared/ui/input'
import { Button } from '@/shared/ui/button'
import { BookCard } from '@/features/library/BookCard'
import { searchBooks } from '@/api/queries/documents'
import type { Book } from '@/api/types'
import { Search, RefreshCw } from 'lucide-react'

export function SearchPage() {
  const navigate = useNavigate()
  const [query, setQuery] = useState('')
  const [results, setResults] = useState<Book[]>([])
  const [total, setTotal] = useState(0)
  const [searching, setSearching] = useState(false)
  const [searched, setSearched] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const handleSearch = useCallback(async (e?: React.FormEvent) => {
    e?.preventDefault()
    if (!query.trim()) return
    setSearching(true)
    setError(null)
    setSearched(true)
    try {
      const data = await searchBooks(query.trim())
      setResults(data.books)
      setTotal(data.total)
    } catch (err) {
      setError(err instanceof Error ? err.message : '搜索失败')
    } finally {
      setSearching(false)
    }
  }, [query])

  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <div>
        <h1 className="text-2xl font-bold tracking-tight">搜索</h1>
        <p className="mt-1 text-sm text-muted-foreground">
          按书名或作者搜索你的书库
        </p>
      </div>

      {/* 搜索框 */}
      <form onSubmit={(e) => { void handleSearch(e) }} className="flex gap-2">
        <Input
          placeholder="输入书名或作者..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="flex-1"
          autoFocus
        />
        <Button type="submit" disabled={searching || !query.trim()}>
          {searching ? (
            <RefreshCw className="h-4 w-4 animate-spin" />
          ) : (
            <Search className="h-4 w-4" />
          )}
        </Button>
      </form>

      {/* 错误 */}
      {error && (
        <div className="rounded-lg border border-red-500/50 bg-red-500/10 p-3 text-sm text-red-400">
          {error}
        </div>
      )}

      {/* 搜索结果 */}
      {searched && (
        <div className="space-y-4">
          <p className="text-sm text-muted-foreground">
            {searching ? '搜索中...' : `找到 ${total} 个结果`}
          </p>
          {results.length > 0 ? (
            <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4">
              {results.map((book) => (
                <BookCard
                  key={book.id}
                  book={book}
                  onClick={() => { void navigate(`/books/${book.id}`) }}
                />
              ))}
            </div>
          ) : (
            !searching && (
              <p className="py-12 text-center text-muted-foreground">
                未找到匹配的书籍
              </p>
            )
          )}
        </div>
      )}
    </div>
  )
}
