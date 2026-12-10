"use client"

import { useState } from "react"
import Link from "next/link"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { auditRequestRoute } from "@/features/audit-logs/request-types"
import { checkAiResponse, type AiResponseCheck } from "../api"

export function AiPanel() {
  const [checking, setChecking] = useState(false)
  const [reply, setReply] = useState<AiResponseCheck | null>(null)
  const [message, setMessage] = useState("")

  async function check() {
    setChecking(true)
    setReply(null)
    setMessage("")
    const { data, error } = await checkAiResponse()
    setReply(data)
    setMessage(error?.message ?? "")
    setChecking(false)
  }

  return (
    <Card id="ai-response-check" className="scroll-mt-24">
      <CardHeader>
        <CardTitle>AI response check</CardTitle>
        <CardDescription>Send a short test message using the provider and model configured on the API server.</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="flex flex-wrap items-center gap-3">
          <Button type="button" className="min-h-11" onClick={check} disabled={checking}>
            {checking ? "Waiting for the model…" : "Test AI response"}
          </Button>
          <Link href={auditRequestRoute("ai")} className="text-sm text-primary underline underline-offset-4">View AI request logs</Link>
        </div>
        <div role="status" aria-live="polite" className="text-sm wrap-anywhere">
          {checking && "Request sent to the configured model…"}
          {message && <p className="text-destructive">Response check failed: {message}</p>}
          {reply && <div className="space-y-2 rounded-lg border p-3">
            <p className="text-xs text-muted-foreground">{reply.provider} / {reply.model}</p>
            <p className="whitespace-pre-wrap">{reply.text}</p>
          </div>}
        </div>
      </CardContent>
    </Card>
  )
}
