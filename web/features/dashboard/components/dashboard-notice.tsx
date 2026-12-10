"use client"

import { useEffect } from "react"
import { AnimatePresence, motion, useReducedMotion } from "motion/react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  Cancel01Icon,
  CheckmarkBadge01Icon,
  FlashIcon,
} from "@hugeicons/core-free-icons"
import { Button } from "@/components/ui/button"
import { spring } from "@/lib/motion"
import { useAppStore } from "@/lib/store"
import { cn } from "@/lib/utils"

const icons = {
  error: Cancel01Icon,
  success: CheckmarkBadge01Icon,
  info: FlashIcon,
}

export function DashboardNotice() {
  const notification = useAppStore((state) => state.notification)
  const setNotification = useAppStore((state) => state.setNotification)
  const reducedMotion = useReducedMotion()

  useEffect(() => {
    if (!notification) return
    const timer = setTimeout(() => setNotification(null), 4000)
    return () => clearTimeout(timer)
  }, [notification, setNotification])

  return (
    <AnimatePresence>
      {notification && (
        <motion.div
          role={notification.type === "error" ? "alert" : "status"}
          initial={reducedMotion ? false : { opacity: 0, y: -10, scale: 0.98 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -6 }}
          transition={reducedMotion ? { duration: 0 } : spring}
          className="fixed top-(--header-offset) right-(--site-gutter) z-50 flex max-w-[min(calc(100%-2*var(--site-gutter)),27rem)] items-center gap-2.5 rounded-2xl border border-border bg-popover px-3 py-2 text-sm text-popover-foreground shadow-lg"
        >
          <HugeiconsIcon
            icon={icons[notification.type]}
            className={cn(
              "size-4 shrink-0",
              notification.type === "error"
                ? "text-destructive"
                : "text-primary"
            )}
            aria-hidden="true"
          />
          <span className="min-w-0 wrap-anywhere">{notification.message}</span>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="ml-auto size-9 shrink-0 rounded-full"
            aria-label="Dismiss notification"
            onClick={() => setNotification(null)}
          >
            <HugeiconsIcon
              icon={Cancel01Icon}
              className="size-3.5"
              aria-hidden="true"
            />
          </Button>
        </motion.div>
      )}
    </AnimatePresence>
  )
}
