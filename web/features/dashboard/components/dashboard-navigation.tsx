"use client"

import Link from "next/link"
import { usePathname } from "next/navigation"
import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react"
import { File01Icon } from "@hugeicons/core-free-icons"
import { NavigationDrawer } from "@/components/mobile-nav"
import {
  REQUEST_TYPES,
  auditRequestRoute,
} from "@/features/audit-logs/request-types"
import { AUDIT_LOGS_ROUTE, WORKSPACE_VIEWS } from "@/lib/navigation"

const requestLinks = [
  { href: AUDIT_LOGS_ROUTE, label: "Request types", icon: File01Icon },
  { href: auditRequestRoute("all"), label: "All requests", icon: File01Icon },
  ...REQUEST_TYPES.map(({ id, label, icon }) => ({
    href: auditRequestRoute(id),
    label,
    icon,
  })),
]

export function DashboardNavigation({
  onNavigate,
}: {
  onNavigate?: () => void
}) {
  const pathname = usePathname()

  function links(
    items: readonly { href: string; label: string; icon: IconSvgElement }[]
  ) {
    return (
      <ul className="grid gap-1">
        {items.map(({ href, label, icon }) => (
          <li key={href}>
            <Link
              href={href}
              onClick={onNavigate}
              aria-current={pathname === href ? "page" : undefined}
              className="flex min-h-11 min-w-0 items-center gap-3 rounded-xl px-3 py-2 text-sm leading-snug font-medium text-muted-foreground outline-none hover:bg-accent hover:text-accent-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset aria-[current=page]:bg-primary/10 aria-[current=page]:text-primary lg:min-h-9"
            >
              <HugeiconsIcon
                icon={icon}
                className="size-4 shrink-0"
                aria-hidden="true"
              />
              <span>{label}</span>
            </Link>
          </li>
        ))}
      </ul>
    )
  }

  return (
    <nav aria-label="Dashboard navigation" className="space-y-5">
      <section aria-label="Workspace" className="space-y-2">
        <h2 className="px-3 text-xs font-semibold tracking-wider text-muted-foreground uppercase">
          Workspace
        </h2>
        {links(WORKSPACE_VIEWS)}
      </section>
      <section
        aria-label="Audit logs"
        className="space-y-2 border-t border-border pt-4"
      >
        <h2 className="px-3 text-xs font-semibold tracking-wider text-muted-foreground uppercase">
          Audit logs
        </h2>
        {links(requestLinks)}
      </section>
    </nav>
  )
}

export function DashboardMenu() {
  return (
    <NavigationDrawer
      title="Dashboard navigation"
      description="Switch workspace views or browse request logs."
    >
      {(close) => <DashboardNavigation onNavigate={close} />}
    </NavigationDrawer>
  )
}
