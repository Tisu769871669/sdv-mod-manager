import { lazy, Suspense, type ReactNode } from "react";
import { AppProvider, useApp, type ViewId } from "./lib/app-context";
import { ConfirmProvider, ToastProvider } from "./components/overlays";
import { ModActionsProvider } from "./components/DisableImpactModal";
import { SaveSafetyProvider } from "./components/SaveSafety";
import { DropOverlay } from "./components/DropOverlay";
import { ModDetailDrawer } from "./components/ModDetailDrawer";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { CrashDialog } from "./components/CrashDialog";
import { AppUpdateWatcher } from "./components/AppUpdate";
import { HotkeyDirectoryModal } from "./components/HotkeyDirectoryModal";
import { Shell } from "./next/Shell";
import { PageSkeleton } from "./components/ui";
import { CommandPalette } from "./next/CommandPalette";
import { Onboarding } from "./next/Onboarding";
import { setUi, useUi } from "./next/ui-store";
import HomePage from "./next/HomePage";
import LibraryPage from "./next/LibraryPage";

const SearchHubPage = lazy(() => import("./pages/SearchHubPage"));
const DiagnosticsPage = lazy(() => import("./pages/DiagnosticsPage"));
const UpdatesStagingPage = lazy(() => import("./pages/UpdatesStagingPage"));
const WorkshopPage = lazy(() => import("./pages/WorkshopPage"));
const ProfilesSavesPage = lazy(() => import("./pages/ProfilesSavesPage"));
const HistoryTrashPage = lazy(() => import("./pages/HistoryTrashPage"));
const SettingsPage = lazy(() => import("./pages/SettingsPage"));
const NpcGalleryPage = lazy(() => import("./pages/NpcGalleryPage"));

const PAGES: Record<ViewId, () => ReactNode> = {
  overview: () => <HomePage />,
  library: () => <LibraryPage />,
  search: () => <SearchHubPage />,
  diagnostics: () => <DiagnosticsPage />,
  updates: () => <UpdatesStagingPage />,
  workshop: () => <WorkshopPage />,
  profiles: () => <ProfilesSavesPage />,
  history: () => <HistoryTrashPage />,
  settings: () => <SettingsPage />,
  npcs: () => <NpcGalleryPage />,
};

function Root() {
  const { view } = useApp();
  const ui = useUi();
  return (
    <>
      <Shell>
        <ErrorBoundary key={view}>
          <Suspense fallback={<PageSkeleton />}>{PAGES[view]()}</Suspense>
        </ErrorBoundary>
      </Shell>
      <ModDetailDrawer />
      <DropOverlay />
      <CommandPalette />
      <HotkeyDirectoryModal open={ui.hotkeys} onClose={() => setUi({ hotkeys: false })} />
      <Onboarding />
      <CrashDialog />
      <AppUpdateWatcher />
    </>
  );
}

export default function App() {
  return (
    <ToastProvider>
      <ConfirmProvider>
        <AppProvider>
          <SaveSafetyProvider>
            <ModActionsProvider>
              <Root />
            </ModActionsProvider>
          </SaveSafetyProvider>
        </AppProvider>
      </ConfirmProvider>
    </ToastProvider>
  );
}
