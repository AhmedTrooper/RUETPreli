"use client"

import { useEffect, useState, type ReactNode } from "react"
import Link from "next/link"
import { HugeiconsIcon } from "@hugeicons/react"
import { ArrowRight01Icon, Menu01Icon } from "@hugeicons/core-free-icons"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import {
  DASHBOARD_ROUTE,
  DESKTOP_NAV_QUERY,
  LANDING_LINKS,
} from "@/lib/navigation"

export function NavigationDrawer({
  title,
  description,
  children,
}: {
  title: string
  description: string
  children: (close: () => void) => ReactNode
}) {
  const [open, setOpen] = useState(false)

  useEffect(() => {
    const desktop = window.matchMedia(DESKTOP_NAV_QUERY)
    const closeOnDesktop = (event: MediaQueryListEvent) => {
      if (event.matches) setOpen(false)
    }
    desktop.addEventListener("change", closeOnDesktop)
    return () => desktop.removeEventListener("change", closeOnDesktop)
  }, [])

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="size-11 rounded-full lg:hidden"
          aria-label="Open navigation menu"
        >
          <HugeiconsIcon
            icon={Menu01Icon}
            className="size-5"
            aria-hidden="true"
          />
        </Button>
      </DialogTrigger>
      <DialogContent side="right" className="space-y-6 p-5 lg:hidden">
        <div className="space-y-2 pr-9">
          <DialogTitle className="text-lg font-semibold">{title}</DialogTitle>
          <DialogDescription className="text-sm">
            {description}
          </DialogDescription>
        </div>
        {children(() => setOpen(false))}
      </DialogContent>
    </Dialog>
  )
}

export function MobileNav() {
  const links = [
    ...LANDING_LINKS,
    { href: DASHBOARD_ROUTE, label: "Operations Dashboard" },
  ]

  return (
    <NavigationDrawer title="Navigation" description="Explore Hackathon Core.">
      {(close) => (
        <nav aria-label="Mobile navigation" className="grid gap-2">
          {links.map(({ href, label }) => (
            <Button
              key={href}
              asChild
              variant="outline"
              className="min-h-11 justify-between gap-2 rounded-xl px-3"
              onClick={close}
            >
              <Link href={href}>
                <span>{label}</span>
                <HugeiconsIcon
                  icon={ArrowRight01Icon}
                  className="size-4 shrink-0 text-muted-foreground"
                  aria-hidden="true"
                />
              </Link>
            </Button>
          ))}
        </nav>
      )}
    </NavigationDrawer>
  )
}
