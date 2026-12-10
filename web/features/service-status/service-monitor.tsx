"use client"

import { useEffect } from "react"
import { motion, useReducedMotion } from "motion/react"
import { useAppStore } from "@/lib/store"
import { Button } from "@/components/ui/button"
import { Badge } from "@/components/ui/badge"
import { Card, CardContent } from "@/components/ui/card"
import { easeOut } from "@/lib/motion"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  DatabaseIcon,
  FlashIcon,
  RadioIcon,
  CloudIcon,
  RefreshIcon,
} from "@hugeicons/core-free-icons"

export function ServiceMonitor() {
  const { health, healthLoading, checkHealth } = useAppStore()
  const reducedMotion = useReducedMotion()

  useEffect(() => {
    checkHealth()
  }, [checkHealth])

  const services = [
    {
      name: "PostgreSQL",
      desc: "Relational persistence with SQLx pool",
      status: health?.services?.postgres,
      icon: DatabaseIcon,
      color: "text-blue-500 dark:text-blue-400",
      gradient: "from-blue-500/20 via-blue-500/10 to-cyan-500/5",
      glow: "hover:border-blue-500/40",
    },
    {
      name: "Redis Cache",
      desc: "Sub-millisecond key-value & streams",
      status: health?.services?.redis,
      icon: FlashIcon,
      color: "text-red-500 dark:text-red-400",
      gradient: "from-red-500/20 via-red-500/10 to-rose-500/5",
      glow: "hover:border-red-500/40",
    },
    {
      name: "NATS JetStream",
      desc: "Distributed message broker & pub/sub",
      status: health?.services?.nats,
      icon: RadioIcon,
      color: "text-emerald-500 dark:text-emerald-400",
      gradient: "from-emerald-500/20 via-emerald-500/10 to-teal-500/5",
      glow: "hover:border-emerald-500/40",
    },
    {
      name: "MinIO S3",
      desc: "High-performance S3 object storage",
      status: health?.services?.s3,
      icon: CloudIcon,
      color: "text-amber-500 dark:text-amber-400",
      gradient: "from-amber-500/20 via-amber-500/10 to-orange-500/5",
      glow: "hover:border-amber-500/40",
    },
  ]

  const isHealthy = health?.status === "ready"

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="relative flex items-center justify-center">
            <span
              className={`h-3 w-3 rounded-full ${
                isHealthy ? "bg-emerald-500" : "bg-amber-500"
              }`}
            />
            {isHealthy && (
              <span className="absolute h-3 w-3 rounded-full bg-emerald-400 opacity-60 motion-safe:animate-ping" />
            )}
          </div>
          <div>
            <div className="flex items-center gap-2">
              <span className="text-xs font-bold uppercase tracking-wider text-foreground">
                Cluster Health
              </span>
              <Badge
                variant={isHealthy ? "default" : "secondary"}
                className={
                  isHealthy
                    ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 hover:bg-emerald-500/20"
                    : "bg-amber-500/15 text-amber-600 dark:text-amber-400 hover:bg-amber-500/20"
                }
              >
                {health?.status ? health.status.toUpperCase() : healthLoading ? "CHECKING" : "UNAVAILABLE"}
              </Badge>
            </div>
            {health?.uptime_seconds !== undefined && (
              <p className="text-xs text-muted-foreground">
                Uptime: {Math.floor(health.uptime_seconds / 60)}m {health.uptime_seconds % 60}s
              </p>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            onClick={() => checkHealth()}
            disabled={healthLoading}
            className="min-h-10 gap-2 rounded-full px-4 hover:border-primary/40"
          >
            <HugeiconsIcon icon={RefreshIcon} className={`size-4 ${healthLoading ? "motion-safe:animate-spin" : ""}`} aria-hidden="true" />
            {healthLoading ? "Verifying..." : "Probe Services"}
          </Button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-3 @min-[35rem]/dashboard:grid-cols-2 @min-[61rem]/dashboard:grid-cols-4 3xl:gap-5">
        {services.map((svc, index) => {
          const isOnline = svc.status === "connected"
          return (
            <motion.div
              key={svc.name}
              initial={reducedMotion ? false : { opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: reducedMotion ? 0 : 0.36, delay: reducedMotion ? 0 : index * 0.04, ease: easeOut }}
              className="min-w-0"
            >
              <Card className={`h-full ${svc.glow}`}>
                <CardContent>
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex min-w-0 flex-1 basis-40 items-start gap-2.5 sm:gap-3">
                      <div className={`flex size-9 sm:size-10 items-center justify-center rounded-xl bg-gradient-to-br ${svc.gradient} ${svc.color} border border-border/50 shadow-inner shrink-0`}>
                        <HugeiconsIcon icon={svc.icon} className="size-4.5 sm:size-5" />
                      </div>
                      <div className="min-w-0">
                        <div className="font-heading text-sm font-semibold text-foreground">
                          {svc.name}
                        </div>
                        <p className="text-xs leading-snug text-muted-foreground">
                          {svc.desc}
                        </p>
                      </div>
                    </div>
                    <Badge
                      variant="outline"
                      className={`text-[10px] sm:text-xs font-semibold uppercase tracking-wider shrink-0 ${
                        isOnline
                          ? "border-emerald-500/30 bg-gradient-to-r from-emerald-500/15 to-emerald-500/5 text-emerald-600 dark:text-emerald-400"
                          : "border-destructive/30 bg-destructive/10 text-destructive"
                      }`}
                    >
                      {svc.status || (healthLoading ? "checking" : "offline")}
                    </Badge>
                  </div>
                </CardContent>
              </Card>
            </motion.div>
          )
        })}
      </div>
    </div>
  )
}
