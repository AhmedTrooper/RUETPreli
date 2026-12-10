import { notFound } from "next/navigation"
import { DashboardWorkspace } from "@/features/dashboard/components/dashboard-workspace"
import { isWorkspaceView, WORKSPACE_VIEWS } from "@/lib/navigation"

export const dynamicParams = false

export function generateStaticParams() {
  return WORKSPACE_VIEWS.filter(({ id }) => id !== "all").map(({ id }) => ({
    view: id,
  }))
}

export default async function WorkspacePage({
  params,
}: {
  params: Promise<{ view: string }>
}) {
  const { view } = await params
  if (!isWorkspaceView(view) || view === "all") notFound()
  return <DashboardWorkspace view={view} />
}
