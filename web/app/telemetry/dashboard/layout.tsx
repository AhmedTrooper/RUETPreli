import type { ReactNode } from "react"
import { ErrorBoundary } from "@/components/error-boundary"
import { PaletteToggle } from "@/components/palette-toggle"
import { SiteHeader } from "@/components/site-header"
import { ThemeToggle } from "@/components/theme-toggle"
import {
  DashboardMenu,
  DashboardNavigation,
} from "@/features/dashboard/components/dashboard-navigation"
import { DashboardNotice } from "@/features/dashboard/components/dashboard-notice"

export default function DashboardLayout({ children }: { children: ReactNode }) {
  return (
    <div className="relative isolate flex min-h-dvh flex-col">
      <div
        aria-hidden="true"
        className="ambient-backdrop bottom-auto h-[38rem]"
      />
      <SiteHeader>
        <PaletteToggle />
        <ThemeToggle />
        <DashboardMenu />
      </SiteHeader>
      <DashboardNotice />
      <div className="site-shell grid flex-1 items-start gap-5 py-5 sm:py-9 lg:grid-cols-[15rem_minmax(0,1fr)] lg:gap-6 3xl:grid-cols-[17rem_minmax(0,1fr)] 3xl:gap-8">
        <aside
          aria-label="Dashboard sidebar"
          className="sticky top-(--header-offset) hidden max-h-[calc(100dvh-var(--header-offset)-1rem)] overflow-y-auto overscroll-contain rounded-2xl border border-border/80 bg-card/90 p-3 shadow-xs lg:block"
        >
          <DashboardNavigation />
        </aside>
        <main
          id="main-content"
          tabIndex={-1}
          className="@container/dashboard min-w-0 space-y-6 outline-none sm:space-y-8"
        >
          <ErrorBoundary>{children}</ErrorBoundary>
        </main>
      </div>
      <footer className="mt-6 border-t border-border/70 text-sm text-muted-foreground">
        <div className="site-shell flex flex-wrap items-center justify-between gap-3 py-5">
          <span>Hackathon Core · Rust Axum + Next.js</span>
          <span className="text-xs">
            PostgreSQL · Redis · NATS · MinIO · WebRTC
          </span>
        </div>
      </footer>
    </div>
  )
}
