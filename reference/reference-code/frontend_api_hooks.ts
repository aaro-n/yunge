//! 参考代码：前端 API Hooks 模式
//!
//! - **对齐**: 本代码是对 `dubinc/dub` 项目中自定义数据获取 Hooks 模式的 TypeScript/TanStack Query 实现。
//!   - **源项目路径**: `/home/li/book/reference/projects/news-ui/dub/apps/web/lib/swr/`
//!   - **核心思想**: 将数据获取逻辑（包括 `useQuery` 的调用、`queryKey` 的管理、`queryFn` 的定义）封装在一个独立的自定义 Hook 中（如 `useBooks`）。
//!   - **本项目适配**: `Dub.co` 使用 SWR，我们将其适配为 `TanStack Query`。同时结合 `openapi-fetch` 客户端，展示了一个完整的、类型安全的、高度封装的数据获取层。
//!
//! - **目的**:
//!   - **简化业务组件**: 组件只需调用 `const { data, isLoading } = useBooks()`，无需关心 API endpoint 或 `queryKey` 的具体细节。
//!   - **高内聚与可维护性**: `queryKey` 和数据获取逻辑内聚一处，便于统一管理缓存、依赖和重构。

import { useQuery, useMutation, useQueryClient, keepPreviousData } from '@tanstack/react-query';
// `api` 是从 openapi-fetch 创建的类型安全客户端
import { api } from '@/shared/api/client';
// `components` 是从 openapi-typescript 生成的类型
import type { components } from '@/shared/api/schema';

type BookDto = components['schemas']['BookDto'];
type ApiError = components['schemas']['ApiError'];

// --- 1. 查询 (GET) Hooks ---

/**
 * 获取书籍列表的 Hook
 * @param page - 页码
 */
export function useBooks(page: number) {
    const queryKey = ['books', page];

    return useQuery<BookDto[], ApiError>({
        queryKey,
        queryFn: async () => {
            const { data, error } = await api.GET('/api/v1/books', {
                params: { query: { page, limit: 20 } },
            });
            if (error) throw error;
            return data;
        },
        staleTime: 5 * 60 * 1000, // 5 分钟
        placeholderData: keepPreviousData, // 翻页时保留旧数据，实现流畅的UI体验
    });
}

/**
 * 获取单本书籍详情的 Hook
 * @param bookId - 书籍 ID
 */
export function useBook(bookId: string | undefined) {
    const queryKey = ['books', bookId];

    return useQuery<BookDto, ApiError>({
        queryKey,
        queryFn: async () => {
            if (!bookId) throw new Error('Book ID is required');
            const { data, error } = await api.GET('/api/v1/books/{id}', {
                params: { path: { id: bookId } },
            });
            if (error) throw error;
            return data;
        },
        enabled: !!bookId, // 只有当 bookId 存在时才执行查询
    });
}


// --- 2. 修改 (Mutation) Hooks ---

/**
 * 创建新书籍的 Hook
 */
export function useCreateBook() {
    const queryClient = useQueryClient();

    return useMutation<BookDto, ApiError, { title: string }>({
        mutationFn: async (newBook) => {
            const { data, error } = await api.POST('/api/v1/books', {
                body: newBook,
            });
            if (error) throw error;
            return data;
        },
        // 成功后，使书籍列表的缓存失效，以触发重新获取
        onSuccess: () => {
            queryClient.invalidateQueries({ queryKey: ['books'] });
        },
    });
}

/*
--- 使用示例 ---

// 在业务组件中 (e.g., LibraryPage.tsx):

function BookList() {
    const [page, setPage] = useState(1);
    const { data: books, isLoading, isError } = useBooks(page); // <-- 使用非常简单

    if (isLoading) return <div>加载中...</div>;
    if (isError) return <div>加载失败</div>;

    return (
        <div>
            {books?.map(book => <div key={book.id}>{book.title}</div>)}
            <button onClick={() => setPage(p => p - 1)}>上一页</button>
            <button onClick={() => setPage(p => p + 1)}>下一页</button>
        </div>
    );
}

// 在另一个组件中 (e.g., CreateBookForm.tsx):
function CreateBookForm() {
    const { mutate, isPending } = useCreateBook(); // <-- 使用同样简单

    const handleSubmit = () => {
        mutate({ title: "New Book from Hook" });
    };

    return <button onClick={handleSubmit} disabled={isPending}>创建书籍</button>;
}
*/
