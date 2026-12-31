import { HashRouter, Navigate, Route, Routes } from "react-router-dom";
import { MainLayout } from "@/components/layout/MainLayout";
import { ToastProvider } from "@/hooks/use-toast";
import { BoardDetailPage } from "@/pages/BoardDetailPage";
import { BoardsPage } from "@/pages/BoardsPage";
import { DropzonePage } from "@/pages/DropzonePage";
import { KnowledgePage } from "@/pages/KnowledgePage";
import { ProjectDetailPage } from "@/pages/ProjectDetailPage";
import { ProjectsPage } from "@/pages/ProjectsPage";
import { PromptDetailPage } from "@/pages/PromptDetailPage";
import { QuickWindowPage } from "@/pages/QuickWindowPage";
import { SettingsPage } from "@/pages/SettingsPage";
import { WorkbenchPage } from "@/pages/WorkbenchPage";
import { AppStoreProvider } from "@/stores/app-store";

export function AppRoutes() {
  return (
    <Routes>
      {/* Compact floating dual-mode quick window (`index.html#/quick`) */}
      <Route path="/quick" element={<QuickWindowPage />} />

      {/* Mini frameless floating dropzone window (`index.html#/dropzone`) */}
      <Route path="/dropzone" element={<DropzonePage />} />

      {/* Main desktop window (`index.html#/`) */}
      <Route path="/" element={<MainLayout />}>
        <Route index element={<KnowledgePage />} />
        <Route path="reverse" element={<WorkbenchPage />} />
        <Route path="boards" element={<BoardsPage />} />
        <Route path="boards/:id" element={<BoardDetailPage />} />
        <Route path="projects" element={<ProjectsPage />} />
        <Route path="projects/:id" element={<ProjectDetailPage />} />
        <Route path="prompts/:id" element={<PromptDetailPage />} />
        <Route path="settings" element={<SettingsPage />} />
      </Route>

      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}

export function App() {
  return (
    <ToastProvider>
      <AppStoreProvider>
        <HashRouter>
          <AppRoutes />
        </HashRouter>
      </AppStoreProvider>
    </ToastProvider>
  );
}

export default App;
