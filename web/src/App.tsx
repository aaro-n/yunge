import { Routes, Route, Navigate } from 'react-router-dom'
import { Shell } from '@/shared/layout/Shell'
import { AuthGuard } from '@/features/auth/AuthGuard'
import { LoginPage } from '@/features/auth/LoginPage'
import { RegisterPage } from '@/features/auth/RegisterPage'
import { HomePage } from '@/features/home/HomePage'
import { LibraryPage } from '@/features/library/LibraryPage'
import { BookDetailPage } from '@/features/book-detail/BookDetailPage'
import { SearchPage } from '@/features/search/SearchPage'
import { SettingsPage } from '@/features/settings/SettingsPage'
import { ReaderPage } from '@/features/reader/ReaderPage'

export default function App() {
  return (
    <Routes>
      {/* 带导航布局的页面 */}
      <Route element={<Shell />}>
        <Route
          path="/"
          element={
            <AuthGuard>
              <HomePage />
            </AuthGuard>
          }
        />
        <Route
          path="/library"
          element={
            <AuthGuard>
              <LibraryPage />
            </AuthGuard>
          }
        />
        <Route
          path="/books/:id"
          element={
            <AuthGuard>
              <BookDetailPage />
            </AuthGuard>
          }
        />
        <Route
          path="/search"
          element={
            <AuthGuard>
              <SearchPage />
            </AuthGuard>
          }
        />
        <Route
          path="/settings"
          element={
            <AuthGuard>
              <SettingsPage />
            </AuthGuard>
          }
        />
      </Route>

      {/* 全屏阅读器（无导航布局） */}
      <Route
        path="/read/:id"
        element={
          <AuthGuard>
            <ReaderPage />
          </AuthGuard>
        }
      />

      {/* 无需认证的页面 */}
      <Route path="/login" element={<LoginPage />} />
      <Route path="/register" element={<RegisterPage />} />
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  )
}
