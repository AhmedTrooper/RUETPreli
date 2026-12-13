import {
  Activity01Icon,
  CloudIcon,
  DatabaseIcon,
  File01Icon,
  FlashIcon,
  RadioIcon,
  ShieldCheckIcon,
  SparklesIcon,
  Wifi01Icon,
} from "@hugeicons/core-free-icons"
import { AUDIT_LOGS_ROUTE } from "@/lib/navigation"

export const QUICK_ROUTES = [
  { label: "All routes", path: "" },
  { label: "/decide", path: "/decide" },
  { label: "/health", path: "/health" },
  { label: "/api/v1/ai", path: "/api/v1/ai" },
  { label: "/api/v1/items", path: "/api/v1/items" },
  { label: "/api/v1/cache", path: "/api/v1/cache" },
] as const

export const REQUEST_TYPES = [
  {
    id: "decide",
    label: "Night Watch",
    description:
      "Real-time rule engine decisions, holds, freezes, and session events.",
    paths: ["/decide"],
    icon: ShieldCheckIcon,
  },
  {
    id: "postgres",
    label: "PostgreSQL",
    description: "Create, read, update, and delete records.",
    paths: ["/api/v1/items"],
    icon: DatabaseIcon,
  },
  {
    id: "redis",
    label: "Redis",
    description: "Cache keys and Redis Stream events.",
    paths: ["/api/v1/cache", "/api/v1/streams"],
    icon: FlashIcon,
  },
  {
    id: "nats",
    label: "NATS",
    description: "Publish messages through JetStream.",
    paths: ["/api/v1/nats"],
    icon: RadioIcon,
  },
  {
    id: "storage",
    label: "Object Storage",
    description: "Upload files, list objects, and generate download links.",
    paths: ["/api/v1/storage"],
    icon: CloudIcon,
  },
  {
    id: "webrtc",
    label: "WebRTC",
    description: "WebSocket upgrades, room lookups, and signaling requests.",
    paths: ["/ws/rtc", "/api/v1/rtc"],
    icon: Wifi01Icon,
  },
  {
    id: "auth",
    label: "Authentication",
    description: "API sign-ins and authenticated identity checks.",
    paths: ["/api/v1/auth"],
    icon: ShieldCheckIcon,
  },
  {
    id: "ai",
    label: "AI",
    description: "Model completion requests.",
    paths: ["/api/v1/ai"],
    icon: SparklesIcon,
  },
  {
    id: "health",
    label: "Health Checks",
    description: "Liveness and readiness probes.",
    paths: ["/health"],
    icon: Activity01Icon,
  },
  {
    id: "audit",
    label: "Audit Access",
    description: "Requests to list and inspect the audit trail itself.",
    paths: ["/api/v1/audit-logs"],
    icon: File01Icon,
  },
  {
    id: "other",
    label: "Other Requests",
    description:
      "Custom endpoints and requests outside the listed service paths.",
    paths: [],
    icon: File01Icon,
  },
] as const

export type AuditRequestType = (typeof REQUEST_TYPES)[number]["id"]
export type AuditView = AuditRequestType | "all"

export function auditRequestRoute(type: AuditView) {
  return `${AUDIT_LOGS_ROUTE}/${type}`
}
