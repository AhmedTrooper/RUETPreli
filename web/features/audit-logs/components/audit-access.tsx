"use client"

import { createContext, useContext, useState, type ReactNode } from "react"

const AuditAccess = createContext<{
  token: string
  setToken: (token: string) => void
} | null>(null)

export function AuditAccessProvider({ children }: { children: ReactNode }) {
  const [token, setToken] = useState("")
  return (
    <AuditAccess.Provider value={{ token, setToken }}>
      {children}
    </AuditAccess.Provider>
  )
}

export function useAuditAccess() {
  const access = useContext(AuditAccess)
  if (!access) throw new Error("AuditAccessProvider is missing")
  return access
}
