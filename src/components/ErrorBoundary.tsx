import { Component, type ErrorInfo, type ReactNode } from "react";
import { ErrorState } from "./ui";

export class ErrorBoundary extends Component<{ children: ReactNode }, { error: unknown }> {
  state: { error: unknown } = { error: null };

  static getDerivedStateFromError(error: unknown) {
    return { error };
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error("[SDV Mod Manager] 视图渲染异常", error, info.componentStack);
  }

  render() {
    if (this.state.error) {
      return <ErrorState error={this.state.error} title="这个页面出了点问题" onRetry={() => this.setState({ error: null })} />;
    }
    return this.props.children;
  }
}
