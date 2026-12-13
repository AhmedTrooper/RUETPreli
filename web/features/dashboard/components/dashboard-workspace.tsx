"use client"

import Link from "next/link"
import { motion, useReducedMotion } from "motion/react"
import { HugeiconsIcon } from "@hugeicons/react"
import { SparklesIcon } from "@hugeicons/core-free-icons"
import { Button } from "@/components/ui/button"
import { AiPanel } from "@/features/ai-agent/components/ai-panel"
import { auditRequestRoute } from "@/features/audit-logs/request-types"
import { AuthPanel } from "@/features/auth/components/auth-panel"
import { CachePanel } from "@/features/cache-manager/components/cache-panel"
import { ItemsPanel } from "@/features/items-crud/components/items-panel"
import { NatsPanel } from "@/features/nats-pubsub/components/nats-panel"
import { StoragePanel } from "@/features/object-storage/components/storage-panel"
import { RtcPanel } from "@/features/realtime-signaling/components/rtc-panel"
import { ServiceMonitor } from "@/features/service-status/service-monitor"
import { StreamPanel } from "@/features/stream-events/components/stream-panel"
import { easeOut } from "@/lib/motion"
import { WORKSPACE_VIEWS, type WorkspaceView } from "@/lib/navigation"
import { useAppStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { DashboardHeading } from "./dashboard-heading"

const panels = {
  all: [
    [AuthPanel, ItemsPanel, CachePanel],
    [AiPanel, StreamPanel, NatsPanel],
    [StoragePanel, RtcPanel],
  ],
  data: [[ItemsPanel, CachePanel], [StoragePanel]],
  realtime: [[StreamPanel, NatsPanel], [RtcPanel]],
  ai: [[AiPanel], [AuthPanel]],
}

export function DashboardWorkspace({ view }: { view: WorkspaceView }) {
  const reducedMotion = useReducedMotion()
  const health = useAppStore((state) => state.health)
  const healthLoading = useAppStore((state) => state.healthLoading)
  const loadDemoData = useAppStore((state) => state.loadDemoData)
  const clearData = useAppStore((state) => state.clearData)
  const healthy = health?.status === "ready"
  const current =
    WORKSPACE_VIEWS.find(({ id }) => id === view) ?? WORKSPACE_VIEWS[0]

  return (
    <>
      <DashboardHeading
        section={
          <span className="flex items-center gap-2">
            <span
              aria-hidden="true"
              className={cn(
                "size-2 shrink-0 rounded-full",
                healthy ? "bg-emerald-500" : "bg-amber-500"
              )}
            />
            {healthy
              ? "Cluster operational"
              : healthLoading
                ? "Checking cluster"
                : "Cluster not ready"}
          </span>
        }
        title={view === "all" ? "Operations Dashboard" : current.label}
        description={current.description}
      >
        <div className="flex flex-wrap items-center gap-2">
          {view === "all" && (
            <>
              <Button
                asChild
                variant="outline"
                className="min-h-11 rounded-full px-4"
              >
                <Link href={auditRequestRoute("decide")}>/decide stats</Link>
              </Button>
              <Button
                asChild
                variant="outline"
                className="min-h-11 rounded-full px-4"
              >
                <a href="#ai-response-check">AI response check</a>
              </Button>
            </>
          )}
          <Button
            type="button"
            variant="outline"
            className="min-h-11 gap-2 rounded-full px-4"
            onClick={loadDemoData}
          >
            <HugeiconsIcon
              icon={SparklesIcon}
              className="size-4 text-primary"
              aria-hidden="true"
            />
            Load demo data
          </Button>
          <Button
            type="button"
            variant="ghost"
            className="min-h-11 rounded-full px-3"
            onClick={clearData}
          >
            Reset view
          </Button>
        </div>
      </DashboardHeading>

      <section aria-label="Service health">
        <ServiceMonitor />
      </section>
      <motion.div
        initial={reducedMotion ? false : { opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: reducedMotion ? 0 : 0.32, ease: easeOut }}
        className={cn(
          "grid min-w-0 items-start gap-4 sm:gap-5 3xl:gap-6 @min-[39rem]/dashboard:grid-cols-2",
          view === "all" && "@min-[65rem]/dashboard:grid-cols-3"
        )}
      >
        {panels[view].map((column, columnIndex) => (
          <div
            key={columnIndex}
            className={cn(
              "grid min-w-0 gap-4 sm:gap-5 3xl:gap-6",
              view === "all" &&
                columnIndex === 2 &&
                "@min-[39rem]/dashboard:col-span-2 @min-[39rem]/dashboard:grid-cols-2 @min-[65rem]/dashboard:col-span-1 @min-[65rem]/dashboard:grid-cols-1"
            )}
          >
            {column.map((Panel, panelIndex) => (
              <Panel key={panelIndex} />
            ))}
          </div>
        ))}
      </motion.div>
    </>
  )
}
