import { z } from "zod"
import { ApiError, apiFetch } from "@/lib/error"

const responseSchema = z.object({
  provider: z.enum(["deepseek", "gemini", "anthropic", "openai"]),
  model: z.string().min(1),
  text: z.string().trim().min(1),
})

export type AiResponseCheck = z.infer<typeof responseSchema>

export async function checkAiResponse(token: string) {
  const { data, error } = await apiFetch<unknown>("/api/v1/ai/response-check", {
    method: "POST",
    cache: "no-store",
    headers: { Authorization: `Bearer ${token}` },
  })
  if (error) return { data: null, error }
  const result = responseSchema.safeParse(data)
  if (!result.success) {
    return { data: null, error: new ApiError(502, "INVALID_RESPONSE", "The API did not return a model reply") }
  }
  return { data: result.data, error: null }
}
