import { StrictMode, lazy, Suspense } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/noto-sans-sc/wght.css";
import "./index.css";
import App from "./App";
import { initAppearance } from "./next/theme";

initAppearance();

// 组件陈列页仅开发环境存在（/#showcase）；生产构建中整段被剔除
const Showcase = import.meta.env.DEV && location.hash === "#showcase" ? lazy(() => import("./dev/Showcase")) : null;

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {Showcase ? (
      <Suspense fallback={null}>
        <Showcase />
      </Suspense>
    ) : (
      <App />
    )}
  </StrictMode>,
);
