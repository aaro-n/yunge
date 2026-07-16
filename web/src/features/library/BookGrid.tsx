import type { Book } from '@/api/types'
import { BookCard } from './BookCard'
import { useNavigate } from 'react-router-dom'

interface BookGridProps {
  books: Book[]
}

export function BookGrid({ books }: BookGridProps) {
  const navigate = useNavigate()

  if (books.length === 0) {
    return (
      <div className="flex h-64 items-center justify-center text-muted-foreground">
        <div className="text-center">
          <p className="text-lg">书架空空如也</p>
          <p className="mt-1 text-sm">点击右上角按钮添加你的第一本书</p>
        </div>
      </div>
    )
  }

  return (
    <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6">
      {books.map((book) => (
        <BookCard
          key={book.id}
          book={book}
          onClick={() => { void navigate(`/books/${book.id}`) }}
        />
      ))}
    </div>
  )
}
