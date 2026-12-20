import { Component, type ReactNode } from "react";

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
  errorInfo: string;
  copied: boolean;
  showDetails: boolean;
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = {
    error: null,
    errorInfo: "",
    copied: false,
    showDetails: false,
  };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo) {
    const stack = info.componentStack || "";
    this.setState({ errorInfo: stack });
    console.error(
      "[Pistachio] UI crash caught by ErrorBoundary:",
      error,
      stack,
    );
  }

  copyError = () => {
    const text = `${this.state.error?.message || "Unknown error"}\n${this.state.error?.stack || ""}\n\nComponent stack:${this.state.errorInfo}`;
    navigator.clipboard.writeText(text).then(() => {
      this.setState({ copied: true });
      setTimeout(() => this.setState({ copied: false }), 2000);
    });
  };

  render() {
    if (this.state.error) {
      return (
        <div className="fixed inset-0 bg-black flex items-center justify-center">
          <div className="max-w-lg w-full mx-4 text-center">
            <p className="text-red-400 text-xs font-mono tracking-[0.2em] mb-4">
              UNEXPECTED ERROR
            </p>

            <p className="text-stone-300 text-base mb-2">
              Something went wrong. Please try again.
            </p>
            <p className="text-stone-500 text-xs mb-8">
              Your MOR is safe. This is a display issue only.
            </p>

            <div className="flex items-center justify-center gap-3 mb-8">
              <button
                onClick={() => window.location.reload()}
                className="px-5 py-2 text-[10px] font-mono tracking-[0.2em] text-green-400 border border-green-500/30 rounded hover:bg-green-500/10 transition-colors"
              >
                RELOAD
              </button>
              <button
                onClick={() => {
                  this.setState({
                    error: null,
                    errorInfo: "",
                    copied: false,
                    showDetails: false,
                  });
                  window.history.back();
                }}
                className="px-5 py-2 text-[10px] font-mono tracking-[0.2em] text-stone-400 border border-stone-600/30 rounded hover:bg-stone-700/20 transition-colors"
              >
                GO BACK
              </button>
            </div>

            {/* Technical details collapsed by default — they belong with a
                bug report, not on the user's screen. The toggle keeps the
                escape hatch for support without leaking implementation
                shapes (component stacks, raw error strings) at first
                glance. */}
            <button
              onClick={() =>
                this.setState({ showDetails: !this.state.showDetails })
              }
              className="text-stone-600 hover:text-stone-400 text-[10px] font-mono tracking-wider transition-colors mb-3"
            >
              {this.state.showDetails
                ? "▼ Hide technical details"
                : "▶ Show technical details"}
            </button>

            {this.state.showDetails && (
              <div className="relative bg-stone-900/80 border border-stone-700/50 rounded-lg p-4 text-left mb-4 max-h-48 overflow-y-auto">
                <button
                  onClick={this.copyError}
                  className="absolute top-2 right-2 p-1.5 text-stone-500 hover:text-stone-300 transition-colors"
                  title="Copy details for support"
                >
                  {this.state.copied ? (
                    <svg
                      className="w-4 h-4 text-green-400"
                      fill="none"
                      viewBox="0 0 24 24"
                      strokeWidth={2}
                      stroke="currentColor"
                    >
                      <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M4.5 12.75l6 6 9-13.5"
                      />
                    </svg>
                  ) : (
                    <svg
                      className="w-4 h-4"
                      fill="none"
                      viewBox="0 0 24 24"
                      strokeWidth={2}
                      stroke="currentColor"
                    >
                      <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M15.666 3.888A2.25 2.25 0 0013.5 2.25h-3c-1.03 0-1.9.693-2.166 1.638m7.332 0c.055.194.084.4.084.612v0a.75.75 0 01-.75.75H9.75a.75.75 0 01-.75-.75v0c0-.212.03-.418.084-.612m7.332 0c.646.049 1.288.11 1.927.184 1.1.128 1.907 1.077 1.907 2.185V19.5a2.25 2.25 0 01-2.25 2.25H6.75A2.25 2.25 0 014.5 19.5V6.257c0-1.108.806-2.057 1.907-2.185a48.208 48.208 0 011.927-.184"
                      />
                    </svg>
                  )}
                </button>
                <code className="text-red-400/80 text-[11px] font-mono break-all whitespace-pre-wrap">
                  {this.state.error.message}
                </code>
                {this.state.errorInfo && (
                  <code className="block text-stone-500 text-[10px] font-mono mt-2 break-all whitespace-pre-wrap">
                    {this.state.errorInfo.slice(0, 500)}
                  </code>
                )}
              </div>
            )}

            <p className="text-stone-700 text-[9px] font-mono mt-4">
              v{(window as any).__SERVER_DATA__?.health?.version || "?"}
            </p>
          </div>
        </div>
      );
    }

    return this.props.children;
  }
}
