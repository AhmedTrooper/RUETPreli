import {
  DatabaseIcon,
  FlashIcon,
  RadioIcon,
  SparklesIcon,
} from "@hugeicons/core-free-icons"

export const LANDING_LINKS = [
  { href: "#subsystems", label: "Subsystems" },
  { href: "#metrics", label: "Architecture" },
  { href: "#telemetry", label: "Telemetry" },
] as const

export const DASHBOARD_ROUTE = "/telemetry/dashboard"
export const AUDIT_LOGS_ROUTE = `${DASHBOARD_ROUTE}/audit-logs`
export const DESKTOP_NAV_QUERY = "(min-width: 64rem)"

export const WORKSPACE_VIEWS = [
  {
    id: "all",
    href: DASHBOARD_ROUTE,
    label: "All Systems",
    icon: FlashIcon,
    description:
      "Monitor services and work with storage, streams, and AI from one workspace.",
  },
  {
    id: "data",
    href: `${DASHBOARD_ROUTE}/data`,
    label: "Data & Storage",
    icon: DatabaseIcon,
    description:
      "Manage PostgreSQL records, Redis cache keys, and objects in S3 storage.",
  },
  {
    id: "realtime",
    href: `${DASHBOARD_ROUTE}/realtime`,
    label: "Streams & PubSub",
    icon: RadioIcon,
    description:
      "Work with Redis Streams, NATS messages, and WebRTC signaling.",
  },
  {
    id: "ai",
    href: `${DASHBOARD_ROUTE}/ai`,
    label: "AI & Auth",
    icon: SparklesIcon,
    description: "Run AI completions and manage your API session.",
  },
] as const

export type WorkspaceView = (typeof WORKSPACE_VIEWS)[number]["id"]

export function isWorkspaceView(value: string): value is WorkspaceView {
  return WORKSPACE_VIEWS.some((view) => view.id === value)
}
