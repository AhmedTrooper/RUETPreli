import type { Metadata } from "next"
import Link from "next/link"
import { HugeiconsIcon } from "@hugeicons/react"
import { ArrowRight01Icon } from "@hugeicons/core-free-icons"
import { Button } from "@/components/ui/button"
import {
  REQUEST_TYPES,
  auditRequestRoute,
} from "@/features/audit-logs/request-types"
import { DashboardHeading } from "@/features/dashboard/components/dashboard-heading"

export const metadata: Metadata = {
  title: "API Audit Logs | Hackathon Core",
}

export default function AuditLogsPage() {
  return (
    <>
      <DashboardHeading
        section="Audit logs"
        title="Request Types"
        description="Choose a request type to see its requests, responses, and status codes."
      >
        <Button
          asChild
          variant="outline"
          className="min-h-11 rounded-full px-4"
        >
          <Link href={auditRequestRoute("all")}>View all requests</Link>
        </Button>
      </DashboardHeading>

      <ul
        aria-label="Request types"
        className="grid gap-4 @min-[33rem]/dashboard:grid-cols-2 @min-[51rem]/dashboard:grid-cols-3 @min-[72rem]/dashboard:grid-cols-4"
      >
        {REQUEST_TYPES.map(({ id, label, description, paths, icon }) => (
          <li key={id} className="min-w-0">
            <Link
              href={auditRequestRoute(id)}
              className="interactive-card group flex h-full min-w-0 flex-col gap-3 rounded-2xl border border-border/80 bg-card/90 p-4 shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring motion-safe:transition-[border-color,box-shadow] motion-safe:duration-200 sm:p-5"
            >
              <span className="grid size-10 place-items-center rounded-xl bg-primary/10 text-primary">
                <HugeiconsIcon
                  icon={icon}
                  className="size-5"
                  aria-hidden="true"
                />
              </span>
              <div className="space-y-1">
                <h2 className="text-lg font-semibold">{label}</h2>
                <p className="text-sm leading-relaxed text-muted-foreground">
                  {description}
                </p>
              </div>
              <div className="flex flex-wrap gap-1.5">
                {paths.map((path) => (
                  <code
                    key={path}
                    className="min-w-0 rounded-md bg-muted/60 px-2 py-1 text-xs wrap-anywhere text-muted-foreground"
                  >
                    {path}
                  </code>
                ))}
              </div>
              <span
                aria-hidden="true"
                className="mt-auto flex items-center gap-2 pt-1 text-sm font-medium text-primary"
              >
                View requests
                <HugeiconsIcon
                  icon={ArrowRight01Icon}
                  className="size-4 motion-safe:transition-transform motion-safe:group-hover:translate-x-0.5"
                />
              </span>
            </Link>
          </li>
        ))}
      </ul>
    </>
  )
}
