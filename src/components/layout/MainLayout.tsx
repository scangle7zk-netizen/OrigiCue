import { NavLink, Outlet } from "react-router-dom";
import {
  FolderKanban,
  FolderOpen,
  Inbox,
  Monitor,
  Moon,
  Settings,
  Sparkles,
  Sun,
  Wand2,
  Zap,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import { APP_NAME, APP_ZH_NAME, type ThemeMode } from "@/types";

const NAV_ITEMS = [
  {
    to: "/",
    end: true,
    label: "知识库 / 灵感箱",
    description: "随手收集、手动整理与检索",
    icon: Inbox,
    testId: "nav-knowledge",
    showInboxBadge: true,
  },
  {
    to: "/reverse",
    end: false,
    label: "反推工作台",
    description: "图片 / 视频提示词反推",
    icon: Wand2,
    testId: "nav-workbench",
    showInboxBadge: false,
  },
  {
    to: "/projects",
    end: false,
    label: "项目与提示词库",
    description: "版本 Diff、回滚与变量",
    icon: FolderKanban,
    testId: "nav-projects",
    showInboxBadge: false,
  },
  {
    to: "/settings",
    end: false,
    label: "系统设置",
    description: "模型、FFmpeg 与悬浮窗",
    icon: Settings,
    testId: "nav-settings",
    showInboxBadge: false,
  },
] as const;

export function MainLayout() {
  const {
    settings,
    ffmpegStatus,
    inboxCount,
    updateSettings,
    setThemeLocal,
  } = useAppStore();
  const { toast } = useToast();

  const handleCycleTheme = async () => {
    const order: ThemeMode[] = ["light", "dark", "system"];
    const nextTheme =
      order[(order.indexOf(settings.theme) + 1) % order.length] ?? "system";
    setThemeLocal(nextTheme);
    try {
      await updateSettings({ theme: nextTheme });
    } catch (err) {
      toast({
        title: "切换主题失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleOpenQuickWindow = async () => {
    try {
      await ipc.showWindow("quick", true, "capture");
    } catch (err) {
      toast({
        title: "无法打开快捷小窗",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleOpenDataDir = async () => {
    try {
      await ipc.openDataDir();
    } catch (err) {
      toast({
        title: "无法打开数据目录",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const ThemeIcon =
    settings.theme === "dark"
      ? Moon
      : settings.theme === "light"
        ? Sun
        : Monitor;
  const themeLabel =
    settings.theme === "dark"
      ? "深色"
      : settings.theme === "light"
        ? "浅色"
        : "跟随系统";

  return (
    <div
      data-testid="main-layout"
      className="flex h-screen w-screen overflow-hidden bg-background text-foreground"
    >
      {/* Left Desktop Sidebar */}
      <aside className="flex w-60 shrink-0 flex-col border-r border-border/80 bg-card/60">
        {/* Brand Header */}
        <div className="flex items-center gap-2.5 px-4 py-4">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-primary text-primary-foreground shadow-sm">
            <Sparkles className="h-4 w-4" />
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              <span className="truncate text-sm font-semibold tracking-tight">
                {APP_NAME}
              </span>
              <span className="text-xs font-medium text-muted-foreground">
                {APP_ZH_NAME}
              </span>
            </div>
            <p className="truncate text-[11px] text-muted-foreground">
              个人灵感与知识库
            </p>
          </div>
        </div>

        <Separator />

        {/* Navigation Links */}
        <nav aria-label="主导航" className="flex-1 space-y-1 p-3">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            return (
              <NavLink
                key={item.to}
                to={item.to}
                end={item.end}
                data-testid={item.testId}
                className={({ isActive }) =>
                  cn(
                    "group flex items-center gap-2.5 rounded-lg px-3 py-2.5 text-sm transition-colors",
                    isActive
                      ? "bg-secondary font-medium text-foreground shadow-sm"
                      : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                  )
                }
              >
                <Icon className="h-4 w-4 shrink-0" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="truncate text-xs font-medium leading-tight">
                      {item.label}
                    </span>
                    {item.showInboxBadge && inboxCount > 0 && (
                      <Badge
                        variant="accent"
                        data-testid="sidebar-inbox-badge"
                        className="shrink-0 px-1.5 py-0 font-mono text-[10px]"
                      >
                        {inboxCount}
                      </Badge>
                    )}
                  </div>
                  <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                    {item.description}
                  </div>
                </div>
              </NavLink>
            );
          })}
        </nav>

        {/* Quick Actions & Status Footer */}
        <div className="space-y-2.5 border-t border-border/80 p-3">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void handleOpenQuickWindow()}
            data-testid="open-quick-window-btn"
            className="w-full justify-between text-xs"
          >
            <span className="flex items-center gap-1.5">
              <Zap className="h-3.5 w-3.5 text-accent-foreground" />
              速记 / 反推小窗
            </span>
            <kbd className="rounded bg-secondary px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
              {settings.globalShortcut}
            </kbd>
          </Button>

          <div className="flex items-center justify-between gap-1.5">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => void handleCycleTheme()}
              data-testid="theme-toggle-btn"
              className="h-8 flex-1 justify-start gap-1.5 px-2 text-xs text-muted-foreground hover:text-foreground"
              title="切换深色/浅色/跟随系统主题"
            >
              <ThemeIcon className="h-3.5 w-3.5" />
              <span>主题：{themeLabel}</span>
            </Button>

            <Button
              type="button"
              variant="ghost"
              size="icon"
              onClick={() => void handleOpenDataDir()}
              className="h-8 w-8 shrink-0 text-muted-foreground hover:text-foreground"
              title="打开本地数据目录"
              aria-label="打开本地数据目录"
            >
              <FolderOpen className="h-3.5 w-3.5" />
            </Button>
          </div>

          <div className="flex items-center justify-between rounded-lg bg-secondary/45 px-2.5 py-1.5 text-[11px]">
            <span className="text-muted-foreground">FFmpeg 状态</span>
            <Badge
              variant={ffmpegStatus.available ? "success" : "warning"}
              className="px-1.5 py-0 text-[10px]"
            >
              {ffmpegStatus.available ? "已就绪" : "未安装"}
            </Badge>
          </div>
        </div>
      </aside>

      {/* Main Content Area */}
      <main className="flex-1 overflow-y-auto bg-background">
        <div className="mx-auto w-full max-w-[1440px] px-6 py-6">
          <Outlet />
        </div>
      </main>
    </div>
  );
}
