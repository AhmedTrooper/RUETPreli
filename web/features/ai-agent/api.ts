import { z } from "zod"
import { ApiError, apiFetch } from "@/lib/error"

const connectionSchema = z.object({
  status: z.literal("connected"),
  provider: z.enum(["deepseek", "gemini", "anthropic", "openai"]),
  model: z.string().min(1),
})

export async function checkAiConnection() {
  const { data, error } = await apiFetch<unknown>("/api/v1/ai/connection", { cache: "no-store" })
  if (error) return { data: null, error }
  const result = connectionSchema.safeParse(data)
  if (!result.success) {
    return { data: null, error: new ApiError(502, "INVALID_RESPONSE", "Unexpected provider connection response") }
  }
  return { data: result.data, error: null }
}
