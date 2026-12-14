import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import App from "./App";
import ProtoApp from "./next/ProtoApp";
import { initAppearance, type Direction, type ModePref } from "./next/theme";

// 第 1 阶段原型：?proto=a|b[&mode=light|dark][&season=spring|summer|autumn|winter]
const params = new URLSearchParams(location.search);
const proto = params.get("proto") as Direction | null;

const root = createRoot(document.getElementById("root")!);
if (proto === "a" || proto === "b") {
  initAppearance({
    direction: proto,
    mode: (params.get("mode") as ModePref | null) ?? (proto === "b" ? "dark" : "system"),
    ...(params.get("season") ? { season: params.get("season") as "spring" } : {}),
  });
  root.render(
    <StrictMode>
      <ProtoApp dir={proto} />
    </StrictMode>,
  );
} else {
  root.render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
