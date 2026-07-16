//! 参考代码：WASM Web Worker 模式
//!
//! - **对齐**: 本代码是对 `18-Web前端MVP方案.md` §8.1 中设计的具体实现。
//!   - **源项目路径**: N/A (设计文档)
//!   - **核心思想**: 将 CPU 密集型任务（如 `jieba-rs` WASM 分词）放到 Web Worker 中执行，避免阻塞浏览器主线程（UI 线程），从而防止页面卡顿。
//!   - **本项目适配**: 提供了 `main.ts` (主线程) 和 `worker.ts` (工作线程) 两个文件。`worker.ts` 负责加载和运行 WASM，`main.ts` 通过 Promise 封装了与 Worker 的异步通信，并包含了超时降级逻辑。
//!
//! - **目的**:
//!   - 提供一个健壮的、生产级的在 Web Worker 中使用 WASM 的模式。
//!   - 确保即使用户输入大量文本进行搜索，应用的 UI 也能保持流畅响应。

// --- 1. Worker 线程 (`worker.ts`) ---
// 这个文件会被主线程作为 `new Worker(...)` 的目标。

// 导入由 wasm-pack 生成的 JS 胶水代码
import init, { cut } from './pkg/jieba_rs.js';

// 初始化 WASM 模块。这是一个异步过程。
const wasmReady = init();

self.onmessage = async (event: MessageEvent<string>) => {
    try {
        // 确保 WASM 模块已加载完成
        await wasmReady;

        const inputText = event.data;
        // 执行 CPU 密集型任务
        const segmentedWords = cut(inputText);
        
        // 将结果发送回主线程
        self.postMessage({ status: 'success', data: segmentedWords });

    } catch (e) {
        // 如果发生错误，将错误信息发回主线程
        self.postMessage({ status: 'error', error: e });
    }
};


// --- 2. 主线程 (`main.ts`) ---
// 业务组件将调用这个文件中导出的函数。

// 创建一个单例 Worker
let worker: Worker | undefined;
function getWorker(): Worker {
    if (!worker) {
        worker = new Worker(new URL('./worker.ts', import.meta.url), {
            type: 'module',
        });
    }
    return worker;
}

// 存储每个消息的回调
const callbacks = new Map<number, { resolve: (data: any) => void; reject: (error: any) => void }>();
let messageId = 0;

// 监听来自 Worker 的消息
getWorker().onmessage = (event: MessageEvent<{ id: number; status: 'success' | 'error'; data?: any; error?: any }>) => {
    const { id, status, data, error } = event.data;
    const callback = callbacks.get(id);
    if (callback) {
        if (status === 'success') {
            callback.resolve(data);
        } else {
            callback.reject(error);
        }
        callbacks.delete(id);
    }
};


/**
 * 调用 Web Worker 对文本进行分词
 * @param text - 需要分词的文本
 * @param timeout - 超时时间（毫秒）
 * @returns 分词后的词语数组
 */
export function segmentText(text: string, timeout = 3000): Promise<string[]> {
    return new Promise((resolve, reject) => {
        const id = messageId++;
        callbacks.set(id, { resolve, reject });

        // 设置超时降级
        const timeoutId = setTimeout(() => {
            if (callbacks.has(id)) {
                callbacks.delete(id);
                // 超时后，可以选择终止 worker 或直接 reject
                // worker.terminate(); 
                reject(new Error('WASM segmentation timed out.'));
            }
        }, timeout);

        // 向 Worker 发送消息
        getWorker().postMessage({ id, text });
    });
}


/*
--- 使用示例 ---

// 在 React 组件中:
async function handleSearch(query: string) {
    try {
        // 在搜索前，先对查询字符串进行分词
        const segmentedTerms = await segmentText(query);
        const finalQuery = segmentedTerms.join(' ');
        
        // 使用分词后的结果进行搜索
        // navigate(`/search?q=${finalQuery}`);

    } catch (error) {
        console.error("分词失败，将使用原始查询进行搜索:", error);
        // 降级：如果 WASM 加载失败或超时，直接使用原始查询字符串
        // navigate(`/search?q=${query}`);
    }
}
*/
