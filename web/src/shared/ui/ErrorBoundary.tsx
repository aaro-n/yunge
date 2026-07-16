import { Component, type ReactNode } from 'react'

interface Props {
  children: ReactNode
  fallback?: ReactNode
}

interface State {
  error: Error | null
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null }

  static getDerivedStateFromError(error: Error): State {
    return { error }
  }

  componentDidCatch(error: Error, info: React.ErrorInfo) {
    console.error('[ErrorBoundary]', error, info)
  }

  handleRetry = () => {
    this.setState({ error: null })
  }

  render() {
    if (this.state.error) {
      if (this.props.fallback) return this.props.fallback
      return (
        <div className="flex min-h-[200px] items-center justify-center">
          <div className="max-w-sm rounded-lg border border-red-500/30 bg-red-500/5 p-6 text-center">
            <p className="text-sm font-medium text-red-400">页面加载出错</p>
            <p className="mt-1 text-xs text-muted-foreground">
              {this.state.error.message}
            </p>
            <button
              onClick={this.handleRetry}
              className="mt-4 rounded-lg bg-primary/20 px-3 py-1.5 text-sm text-primary hover:bg-primary/30"
            >
              重试
            </button>
          </div>
        </div>
      )
    }
    return this.props.children
  }
}
