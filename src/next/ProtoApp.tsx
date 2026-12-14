// 第 1 阶段 · 两个视觉方向的可点击原型（首页 + 我的模组为新设计，其余页面沿用旧页面以便整体点击浏览）
import { lazy, Suspense, useEffect, type ReactNode } from "react";
import { AppProvider, useApp, type ViewId } from "../lib/app-context";
import { ConfirmProvider, ToastProvider } from "../components/overlays";
import { ModActionsProvider } from "../components/DisableImpactModal";
import { DropOverlay } from "../components/DropOverlay";
import { ModDetailDrawer } from "../components/ModDetailDrawer";
import { ErrorBoundary } from "../components/ErrorBoundary";
import { LoadingBlock } from "../components/ui";
import type { Direction } from "./theme";
import { ShellA } from "./a/ShellA";
import { HomeA } from "./a/HomeA";
import { LibraryA } from "./a/LibraryA";
import { ShellB } from "./b/ShellB";
import { HomeB } from "./b/HomeB";
import { LibraryB } from "./b/LibraryB";

const SearchHubPage = lazy(() => import("../pages/SearchHubPage"));
const DiagnosticsPage = lazy(() => import("../pages/DiagnosticsPage"));
const UpdatesStagingPage = lazy(() => import("../pages/UpdatesStagingPage"));
const WorkshopPage = lazy(() => import("../pages/WorkshopPage"));
const ProfilesSavesPage = lazy(() => import("../pages/ProfilesSavesPage"));
const HistoryTrashPage = lazy(() => import("../pages/HistoryTrashPage"));
const SettingsPage = lazy(() => import("../pages/SettingsPage"));

function pageFor(view: ViewId, dir: Direction): ReactNode {
  switch (view) {
    case "overview":
      return dir === "a" ? <HomeA /> : <HomeB />;
    case "library":
      return dir === "a" ? <LibraryA /> : <LibraryB />;
    case "search":
      return <SearchHubPage />;
    case "diagnostics":
      return <DiagnosticsPage />;
    case "updates":
      return <UpdatesStagingPage />;
    case "workshop":
      return <WorkshopPage />;
    case "profiles":
      return <ProfilesSavesPage />;
    case "history":
      return <HistoryTrashPage />;
    case "settings":
      return <SettingsPage />;
  }
}

function Inner({ dir }: { dir: Direction }) {
  const { view, navigate } = useApp();
  useEffect(() => {
    const v = new URLSearchParams(location.search).get("view") as ViewId | null;
    navigate(v ?? "overview");
  }, [navigate]);
  const Shell = dir === "a" ? ShellA : ShellB;
  return (
    <>
      <Shell>
        <ErrorBoundary key={view}>
          <Suspense fallback={<LoadingBlock rows={6} />}>{pageFor(view, dir)}</Suspense>
        </ErrorBoundary>
      </Shell>
      <ModDetailDrawer />
      <DropOverlay />
    </>
  );
}

export default function ProtoApp({ dir }: { dir: Direction }) {
  return (
    <ToastProvider>
      <ConfirmProvider>
        <AppProvider>
          <ModActionsProvider>
            <Inner dir={dir} />
          </ModActionsProvider>
        </AppProvider>
      </ConfirmProvider>
    </ToastProvider>
  );
}
