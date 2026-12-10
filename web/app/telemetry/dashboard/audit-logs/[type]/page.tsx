import type { Metadata } from "next"
import Link from "next/link"
import { notFound } from "next/navigation"
import { Button } from "@/components/ui/button"
import { AuditLogPanel } from "@/features/audit-logs/components/audit-log-panel"
import { REQUEST_TYPES } from "@/features/audit-logs/request-types"
import { DashboardHeading } from "@/features/dashboard/components/dashboard-heading"
import { AUDIT_LOGS_ROUTE } from "@/lib/navigation"

const views = [
  {
    id: "all",
    label: "All Requests",
    description: "Browse requests across all API endpoints.",
    paths: [],
  },
  ...REQUEST_TYPES,
] as const

type Props = { params: Promise<{ type: string }> }

export const dynamicParams = false

export function generateStaticParams() {
  return views.map(({ id }) => ({ type: id }))
}

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { type } = await params
  const view = views.find(({ id }) => id === type)
  return { title: `${view?.label ?? "Audit Logs"} | Hackathon Core` }
}

export default async function AuditTypePage({ params }: Props) {
  const { type } = await params
  const view = views.find(({ id }) => id === type)
  if (!view) notFound()

  return (
    <>
      <DashboardHeading
        section="Audit logs"
        title={
          view.id === "all" || view.id === "other"
            ? view.label
            : `${view.label} Requests`
        }
        description={view.description}
      >
        <Button
          asChild
          variant="outline"
          className="min-h-11 rounded-full px-4"
        >
          <Link href={AUDIT_LOGS_ROUTE}>← Request types</Link>
        </Button>
      </DashboardHeading>
      {view.paths.length > 0 && (
        <ul aria-label="Endpoint families" className="flex flex-wrap gap-2">
          {view.paths.map((path) => (
            <li key={path} className="min-w-0">
              <code className="inline-block rounded-lg border border-border bg-muted/50 px-2.5 py-1 text-xs wrap-anywhere text-muted-foreground">
                {path}
              </code>
            </li>
          ))}
        </ul>
      )}
      <AuditLogPanel key={view.id} view={view.id} />
    </>
  )
}
