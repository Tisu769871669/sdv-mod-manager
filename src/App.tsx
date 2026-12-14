import { lazy, Suspense, type ReactNode } from "react";
import { AppProvider, useApp, type ViewId } from "./lib/app-context";
import { ConfirmProvider, ToastProvider } from "./components/overlays";
import { ModActionsProvider } from "./components/DisableImpactModal";
import { CommandBar } from "./components/CommandBar";
import { NavRail } from "./components/NavRail";
import { StatusBar } from "./components/StatusBar";
import { DropOverlay } from "./components/DropOverlay";
import { ModDetailDrawer } from "./components/ModDetailDrawer";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { LoadingBlock } from "./components/ui";
import LibraryPage from "./pages/LibraryPage";

const OverviewPage = lazy(() => import("./pages/OverviewPage"));
const SearchHubPage = lazy(() => import("./pages/SearchHubPage"));
const DiagnosticsPage = lazy(() => import("./pages/DiagnosticsPage"));
const UpdatesStagingPage = lazy(() => import("./pages/UpdatesStagingPage"));
const WorkshopPage = lazy(() => import("./pages/WorkshopPage"));
const ProfilesSavesPage = lazy(() => import("./pages/ProfilesSavesPage"));
const HistoryTrashPage = lazy(() => import("./pages/HistoryTrashPage"));
const SettingsPage = lazy(() => import("./pages/SettingsPage"));

const PAGES: Record<ViewId, () => ReactNode> = {
  overview: () => <OverviewPage />,
  library: () => <LibraryPage />,
  search: () => <SearchHubPage />,
  diagnostics: () => <DiagnosticsPage />,
  updates: () => <UpdatesStagingPage />,
  workshop: () => <WorkshopPage />,
  profiles: () => <ProfilesSavesPage />,
  history: () => <HistoryTrashPage />,
  settings: () => <SettingsPage />,
};

function Shell() {
  const { view } = useApp();
  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-canvas text-ink">
      <CommandBar />
      <div className="flex min-h-0 flex-1">
        <NavRail />
        <main className="paper flex min-w-0 flex-1 flex-col overflow-hidden">
          <ErrorBoundary key={view}>
            <Suspense fallback={<LoadingBlock rows={6} />}>{PAGES[view]()}</Suspense>
          </ErrorBoundary>
        </main>
      </div>
      <StatusBar />
      <ModDetailDrawer />
      <DropOverlay />
    </div>
  );
}

export default function App() {
  return (
    <ToastProvider>
      <ConfirmProvider>
        <AppProvider>
          <ModActionsProvider>
            <Shell />
          </ModActionsProvider>
        </AppProvider>
      </ConfirmProvider>
    </ToastProvider>
  );
}
