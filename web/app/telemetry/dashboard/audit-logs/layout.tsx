import type { ReactNode } from "react"
import { AuditAccessProvider } from "@/features/audit-logs/components/audit-access"

export default function AuditLayout({ children }: { children: ReactNode }) {
  return <AuditAccessProvider>{children}</AuditAccessProvider>
}
